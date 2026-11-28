//! User font files for the font file installer (`FONT-8`, roadmap M8).
//!
//! This is GumiCord's divergence from upstream: upstream only substitutes
//! installed families through [`crate::gpui_font`], while this module registers
//! a font file the user picks with DirectWrite's own `add_fonts`, so the family
//! resolves in-process without touching the system font set.
//!
//! The `DirectWriteTextSystem` is captured from `font_id`'s `&self` (the `rdx`
//! argument), so no `TextSystem` field offset is needed. `fonts.conf` uses the
//! same `key=value` shape as `launcher.conf`.

use std::{
   borrow::Cow,
   fs,
   path::{
      Path,
      PathBuf,
   },
   sync::{
      Mutex,
      OnceLock,
      PoisonError,
   },
};

/// The largest font file accepted, 64 MiB. Bounds memory and parse time.
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;

/// The extensions the picker and `install` accept, lowercase without the dot.
const EXTENSIONS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];

/// The chosen font file, as `fonts.conf` stores it.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FontConfig {
   /// Whether a file is chosen and should be registered on the next start.
   pub enabled:       bool,
   /// The family name read from the file's `name` table.
   pub family:        String,
   /// Path to the copied file, relative to GumiCord's home.
   pub file:          String,
   /// The original file name, for display only.
   pub original_name: String,
}

impl FontConfig {
   /// Reads `text`, keeping the default for every key it lacks or can't read.
   #[must_use]
   pub fn parse(text: &str) -> Self {
      let mut config = Self::default();
      for line in text.lines() {
         let Some((key, value)) = line.split_once('=') else {
            continue;
         };
         let value = value.trim();
         match key.trim() {
            "enabled" => {
               config.enabled = match value {
                  "true" => true,
                  "false" => false,
                  _ => continue,
               };
            },
            "family" => config.family = String::from(value),
            "file" => config.file = String::from(value),
            "original_name" => config.original_name = String::from(value),
            _ => {},
         }
      }
      config
   }

   #[must_use]
   pub fn render(&self) -> String {
      format!(
         "enabled={}\nfamily={}\nfile={}\noriginal_name={}\n",
         self.enabled, self.family, self.file, self.original_name
      )
   }
}

fn home() -> Option<PathBuf> {
   phoenix_runtime::state().map(|state| state.home.clone())
}

fn config_path() -> Option<PathBuf> {
   home().map(|home| home.join("fonts.conf"))
}

/// The folder copied font files live in.
pub fn dir() -> Option<PathBuf> {
   home().map(|home| home.join("fonts"))
}

/// The saved config, or the default when there is none yet. An enabled config
/// whose `file` escapes GumiCord's home is treated as disabled.
pub fn load() -> FontConfig {
   config_path()
      .and_then(|path| fs::read_to_string(path).ok())
      .map_or_else(FontConfig::default, |text| {
         let config = FontConfig::parse(&text);
         if config.enabled && !contained(&config.file) {
            return FontConfig {
               enabled: false,
               ..config
            };
         }
         config
      })
}

/// Writes `config` atomically, so a crash cannot leave a half-written file.
pub fn save(config: &FontConfig) -> Result<(), String> {
   let path = config_path().ok_or("the runtime has not started")?;
   if let Some(parent) = path.parent() {
      fs::create_dir_all(parent).map_err(|err| format!("{}: {err}", parent.display()))?;
   }
   let tmp = path.with_extension(format!("conf.{}", std::process::id()));
   fs::write(&tmp, config.render()).map_err(|err| format!("{}: {err}", tmp.display()))?;
   fs::rename(&tmp, &path).map_err(|err| format!("{}: {err}", path.display()))
}

/// Clears the choice, leaving any copied file in place.
pub fn clear() -> Result<(), String> {
   *PENDING.lock().unwrap_or_else(PoisonError::into_inner) = None;
   save(&FontConfig::default())
}

/// Selects an installed system font by family name: no file is registered, the
/// substitution just targets the installed family. Applies live.
pub fn use_system(family: &str) {
   let config = FontConfig {
      enabled:       !family.is_empty(),
      family:        family.to_owned(),
      file:          String::new(),
      original_name: String::new(),
   };
   if let Err(err) = save(&config) {
      trace(&format!("use_system save: {err}"));
   }
}

/// Whether installing a font file is supported. Registration uses DirectWrite's
/// `add_fonts`, so it is Windows-only; other platforms can still pick installed
/// families through the system-font dropdown.
#[must_use]
pub const fn file_install_supported() -> bool {
   cfg!(windows)
}

/// Installed system font families by their English name, sorted.
///
/// Windows uses DirectWrite (fast, includes per-user and system fonts). Other
/// platforms scan the standard font directories and read each file's `name`
/// table, so there is no platform FFI. The result is cached for the process.
#[must_use]
pub fn system_families() -> Vec<String> {
   #[cfg(windows)]
   {
      crate::gpui_font::dwrite::families()
   }
   #[cfg(not(windows))]
   {
      static CACHE: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
      CACHE.get_or_init(scan_font_dirs).clone()
   }
}

/// The standard font directories for this platform.
#[cfg(not(windows))]
fn font_dirs() -> Vec<PathBuf> {
   let mut dirs = Vec::new();
   #[cfg(target_os = "linux")]
   {
      dirs.push(PathBuf::from("/usr/share/fonts"));
      dirs.push(PathBuf::from("/usr/local/share/fonts"));
      if let Some(home) = std::env::var_os("HOME") {
         let home = PathBuf::from(home);
         dirs.push(home.join(".fonts"));
         dirs.push(home.join(".local/share/fonts"));
      }
   }
   #[cfg(target_os = "macos")]
   {
      dirs.push(PathBuf::from("/System/Library/Fonts"));
      dirs.push(PathBuf::from("/Library/Fonts"));
      if let Some(home) = std::env::var_os("HOME") {
         dirs.push(PathBuf::from(home).join("Library/Fonts"));
      }
   }
   dirs
}

/// Every family name found under the platform's font directories.
#[cfg(not(windows))]
fn scan_font_dirs() -> Vec<String> {
   let mut out = Vec::new();
   for dir in font_dirs() {
      collect_families(&dir, &mut out);
   }
   out.retain(|name| !name.trim().is_empty());
   out.sort_by_key(|name| name.to_lowercase());
   out.dedup();
   out
}

#[cfg(not(windows))]
fn collect_families(dir: &Path, out: &mut Vec<String>) {
   let Ok(entries) = fs::read_dir(dir) else {
      return;
   };
   for entry in entries.flatten() {
      let path = entry.path();
      if path.is_dir() {
         collect_families(&path, out);
         continue;
      }
      let is_font = path
         .extension()
         .and_then(|ext| ext.to_str())
         .is_some_and(|ext| EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str()));
      if !is_font {
         continue;
      }
      // Read at most MAX_BYTES; a font's name table is near the start.
      if let Ok(bytes) = fs::read(&path)
         && bytes.len() as u64 <= MAX_BYTES
         && let Ok(family) = family_of(&bytes)
      {
         out.push(family);
      }
   }
}

/// The font bytes waiting to be registered, set by [`apply`] at startup.
static PENDING: Mutex<Option<Vec<u8>>> = Mutex::new(None);
/// The captured `&DirectWriteTextSystem`, from `font_id`'s `rdx`.
static TEXT_SYSTEM: OnceLock<usize> = OnceLock::new();
/// `DirectWriteTextSystem::add_fonts` (vtable slot 0), from the locator.
static ADD_FONTS: OnceLock<usize> = OnceLock::new();
/// Whether registration ran, so it is attempted at most once per process.
static REGISTERED: OnceLock<()> = OnceLock::new();

/// The family to substitute for the main font, if a file is chosen and its path
/// is contained. The file's bytes are staged so the `font_id` observer can
/// register them with DirectWrite. Until registration runs, GPUI falls back to
/// its UI font for an unknown family, which is safe.
pub fn apply() -> Option<String> {
   let config = load();
   if !config.enabled || !contained(&config.file) || config.family.is_empty() {
      trace("apply: no file font configured");
      return None;
   }
   if let Some(path) = home().map(|home| home.join(&config.file))
      && let Ok(bytes) = fs::read(&path)
   {
      trace(&format!("apply: staged {} bytes for {}", bytes.len(), config.family));
      *PENDING.lock().unwrap_or_else(PoisonError::into_inner) = Some(bytes);
   }
   Some(config.family)
}

/// Locates `font_id` and `add_fonts` and observes `font_id` to capture the
/// text system. x86-64 only; elsewhere the font changer stays off.
#[cfg(target_arch = "x86_64")]
pub fn install_hook(image: &phoenix_hook::image::Image<'static>) {
   hook::install(image);
}

#[cfg(not(target_arch = "x86_64"))]
pub fn install_hook(_image: &phoenix_hook::image::Image<'static>) {}

#[cfg(target_arch = "x86_64")]
mod hook {
   use std::sync::{
      OnceLock,
      PoisonError,
   };

   use phoenix_hook::{
      image::Image,
      x86::{
         Observed,
         Regs,
         observe,
      },
   };
   use phoenix_sigs::desktop;

   use super::{
      ADD_FONTS,
      PENDING,
      REGISTERED,
      TEXT_SYSTEM,
      register,
      trace,
   };

   static HOOK: OnceLock<Observed> = OnceLock::new();

   pub(super) fn install(image: &Image<'static>) {
      let (font_id, add_fonts) = match desktop::direct_write_fonts(image) {
         Ok(found) => found,
         Err(err) => {
            trace(&format!("locate failed: {err}"));
            log::warn!("gumicord fonts: {err}, font changer disabled");
            return;
         },
      };
      let _ = ADD_FONTS.set(add_fonts);
      match unsafe { observe(image, font_id, on_font_id, 0) } {
         Ok(observed) => {
            let _ = HOOK.set(observed);
            trace(&format!("observing font_id @ {font_id:#x}"));
         },
         Err(err) => trace(&format!("observe failed: {err}")),
      }
   }

   /// `font_id(sret, &self, &Font)`: `rdx` is `&DirectWriteTextSystem`.
   extern "C" fn on_font_id(_: usize, regs: &Regs) {
      let this = usize::try_from(regs.args()[1]).unwrap_or(0);
      if this != 0 {
         let _ = TEXT_SYSTEM.set(this);
      }
      if REGISTERED.get().is_some() {
         return;
      }
      let (Some(this), Some(add_fonts)) = (
         TEXT_SYSTEM.get().copied(),
         ADD_FONTS.get().copied(),
      ) else {
         return;
      };
      let Some(bytes) = PENDING.lock().unwrap_or_else(PoisonError::into_inner).take() else {
         return;
      };
      let _ = REGISTERED.set(());
      trace(&format!("registering {} bytes with this={this:#x}", bytes.len()));
      register(this, add_fonts, &bytes);
   }
}

/// `DirectWriteTextSystem`'s `add_fonts`: `fn(&self, Vec<Cow>) -> Result<()>`,
/// passed as `this` and a pointer to the `Vec`, returning a pointer-sized
/// `Result` (null is `Ok`).
type AddFonts =
   unsafe extern "Rust" fn(data: *mut u8, fonts: *const Vec<Cow<'static, [u8]>>) -> *mut u8;

/// Calls `add_fonts(this, Vec<Cow::Borrowed(bytes)>)`. The `Vec` is forgotten
/// after the call to avoid a double free through the by-value ABI.
fn register(this: usize, add_fonts: usize, bytes: &[u8]) {
   // SAFETY: the font bytes must outlive the call, so they are leaked.
   let leaked: &'static [u8] = Box::leak(bytes.to_vec().into_boxed_slice());
   let fonts: Vec<Cow<'static, [u8]>> = vec![Cow::Borrowed(leaked)];
   // SAFETY: `add_fonts` is a validated executable image pointer with the
   // layout above.
   let add: AddFonts = unsafe { std::mem::transmute(add_fonts) };
   let result = std::panic::catch_unwind(|| unsafe {
      add(this as *mut u8, std::ptr::addr_of!(fonts))
   });
   match result {
      Ok(ptr) if ptr.is_null() => {
         trace("add_fonts ok");
         log::info!("gumicord fonts: registered a font with DirectWrite");
      },
      Ok(_) => {
         trace("add_fonts returned an error");
         log::warn!("gumicord fonts: DirectWrite add_fonts returned an error");
      },
      Err(_) => {
         trace("add_fonts panicked");
         log::warn!("gumicord fonts: DirectWrite add_fonts panicked");
      },
   }
   std::mem::forget(fonts);
}

/// Appends a diagnostic line to `home/font-register.log`.
fn trace(message: &str) {
   use std::io::Write as _;
   let Some(path) = home().map(|home| home.join("font-register.log")) else {
      return;
   };
   if let Some(parent) = path.parent() {
      let _ = fs::create_dir_all(parent);
   }
   let line = format!(
      "{}: {message}\n",
      std::time::SystemTime::now()
         .duration_since(std::time::UNIX_EPOCH)
         .map_or(0, |d| d.as_secs())
   );
   let _ = std::fs::OpenOptions::new()
      .create(true)
      .append(true)
      .open(&path)
      .and_then(|mut file| file.write_all(line.as_bytes()));
}

/// Whether `name` has an accepted font extension.
#[must_use]
pub fn is_font_name(name: &str) -> bool {
   name.rsplit_once('.')
      .is_some_and(|(stem, ext)| {
         !stem.is_empty() && EXTENSIONS.contains(&ext.to_ascii_lowercase().as_str())
      })
}

/// The relative `file` is safe to open under `home`: no absolute path and no
/// `..` component.
#[must_use]
pub fn contained(file: &str) -> bool {
   let path = Path::new(file);
   !path.is_absolute()
      && !file.contains("..")
      && path
         .components()
         .all(|c| matches!(c, std::path::Component::Normal(_)))
}

/// Reads `bytes` as an sfnt font and returns its family name.
///
/// Accepts TrueType (`.ttf`), OpenType/CFF (`.otf`), and collections
/// (`.ttc`/`.otc`). Returns an error for anything it cannot parse, and never
/// panics on truncated or hostile input.
pub fn family_of(bytes: &[u8]) -> Result<String, String> {
   let base = sfnt_base(bytes)?;
   let tables = table_directory(bytes, base)?;
   let name = tables
      .iter()
      .find(|table| &table.tag == b"name")
      .ok_or("this font has no name table")?;
   let names = bytes
      .get(name.offset..name.offset + name.length)
      .ok_or("the name table is out of bounds")?;
   family_from_names(names)
}

/// The offset of the first font's offset table: `0` for a plain sfnt, or the
/// first offset in a `ttcf` collection.
fn sfnt_base(bytes: &[u8]) -> Result<usize, String> {
   let tag = bytes.get(..4).ok_or("this file is too short to be a font")?;
   if tag == b"ttcf" {
      let count = u32::from_be_bytes(bytes.get(8..12).ok_or("truncated ttc header")?.try_into().map_err(|_| "truncated ttc header")?) as usize;
      let first = bytes
         .get(12..16)
         .ok_or("truncated ttc header")
         .and_then(|b| b.try_into().map(u32::from_be_bytes).map_err(|_| "truncated ttc header"))?
         as usize;
      if count == 0 || first == 0 {
         return Err("this font collection is empty".to_owned());
      }
      return Ok(first);
   }
   if matches!(tag, b"\x00\x01\x00\x00" | b"OTTO" | b"true" | b"typ1") {
      return Ok(0);
   }
   Err("this file is not a supported font".to_owned())
}

struct Table {
   tag:    [u8; 4],
   offset: usize,
   length: usize,
}

/// The table directory at `base`, every record bounds-checked.
fn table_directory(bytes: &[u8], base: usize) -> Result<Vec<Table>, String> {
   let header = bytes
      .get(base..base + 12)
      .ok_or("truncated font header")?;
   let num = u16::from_be_bytes([header[4], header[5]]) as usize;
   let mut tables = Vec::with_capacity(num.min(4096));
   for i in 0..num {
      let at = base + 12 + i * 16;
      let record = bytes.get(at..at + 16).ok_or("truncated table directory")?;
      let tag = [record[0], record[1], record[2], record[3]];
      let offset = u32::from_be_bytes([record[8], record[9], record[10], record[11]]) as usize;
      let length = u32::from_be_bytes([record[12], record[13], record[14], record[15]]) as usize;
      if offset + length > bytes.len() {
         return Err("a font table is out of bounds".to_owned());
      }
      tables.push(Table { tag, offset, length });
   }
   Ok(tables)
}

/// The family name (name ID 1) from a `name` table, preferring Windows Unicode
/// and falling back to Macintosh Roman.
fn family_from_names(names: &[u8]) -> Result<String, String> {
   let count = u16::from_be_bytes([names[2], names[3]]) as usize;
   let strings = u16::from_be_bytes([names[4], names[5]]) as usize;
   let mut fallback: Option<String> = None;
   for i in 0..count {
      let at = 6 + i * 12;
      let Some(record) = names.get(at..at + 12) else {
         break;
      };
      let platform = u16::from_be_bytes([record[0], record[1]]);
      let encoding = u16::from_be_bytes([record[2], record[3]]);
      let name_id = u16::from_be_bytes([record[6], record[7]]);
      if name_id != 1 {
         continue;
      }
      let length = u16::from_be_bytes([record[8], record[9]]) as usize;
      let offset = u16::from_be_bytes([record[10], record[11]]) as usize;
      let start = strings + offset;
      let Some(raw) = names.get(start..start + length) else {
         continue;
      };
      let decoded = if platform == 3 && encoding == 1 {
         decode_utf16be(raw)
      } else if platform == 1 {
         Some(decode_mac_roman(raw))
      } else {
         None
      };
      if let Some(name) = decoded.filter(|name| !name.trim().is_empty()) {
         if platform == 3 {
            return Ok(name);
         }
         fallback.get_or_insert(name);
      }
   }
   fallback.ok_or_else(|| "this font has no usable family name".to_owned())
}

fn decode_utf16be(raw: &[u8]) -> Option<String> {
   if !raw.len().is_multiple_of(2) {
      return None;
   }
   let units = raw
      .as_chunks::<2>()
      .0
      .iter()
      .map(|pair| u16::from_be_bytes(*pair));
   Some(char::decode_utf16(units).map(|r| r.unwrap_or('\u{fffd}')).collect())
}

/// Macintosh Roman is ASCII for the printable range a family name uses, which
/// is enough to display it; non-ASCII bytes become the replacement character.
fn decode_mac_roman(raw: &[u8]) -> String {
   raw.iter()
      .map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '\u{fffd}' })
      .collect()
}

/// Copies the font file at `src` into GumiCord's home under a content hash and
/// records it, returning the saved config. `original` is the display name.
pub fn install(src: &Path, original: &str) -> Result<FontConfig, String> {
   if !is_font_name(original) {
      return Err("choose a .ttf, .otf, .ttc, or .otc file".to_owned());
   }
   let len = fs::metadata(src)
      .map_err(|err| format!("{}: {err}", src.display()))?
      .len();
   if len > MAX_BYTES {
      return Err(format!("font file is too large (max {} MiB)", MAX_BYTES / 1024 / 1024));
   }
   let bytes = fs::read(src).map_err(|err| format!("{}: {err}", src.display()))?;
   let family = family_of(&bytes)?;
   let dir = dir().ok_or("the runtime has not started")?;
   fs::create_dir_all(&dir).map_err(|err| format!("{}: {err}", dir.display()))?;
   let ext = original
      .rsplit_once('.')
      .map_or_else(|| "ttf".to_owned(), |(_, ext)| ext.to_ascii_lowercase());
   let name = format!("{:08x}-{}.{}", crc32fast::hash(&bytes), bytes.len(), ext);
   let dest = dir.join(&name);
   if !dest.is_file() {
      fs::write(&dest, &bytes).map_err(|err| format!("{}: {err}", dest.display()))?;
   }
   let config = FontConfig {
      enabled:       true,
      family,
      file:          format!("fonts/{name}"),
      original_name: original.to_owned(),
   };
   save(&config)?;
   Ok(config)
}

#[cfg(test)]
mod tests {
   use super::{
      FontConfig,
      contained,
      family_of,
      is_font_name,
   };

   fn sfnt(tables: &[(&[u8; 4], &[u8])]) -> Vec<u8> {
      let num = tables.len() as u16;
      let data_start = 12 + tables.len() * 16;
      let mut out = vec![0u8, 1, 0, 0];
      out.extend_from_slice(&num.to_be_bytes());
      out.extend_from_slice(&[0; 6]);
      let mut offset = data_start;
      for &(tag, data) in tables {
         out.extend_from_slice(tag);
         out.extend_from_slice(&0u32.to_be_bytes());
         out.extend_from_slice(&(offset as u32).to_be_bytes());
         out.extend_from_slice(&(data.len() as u32).to_be_bytes());
         offset += data.len();
      }
      for &(_, data) in tables {
         out.extend_from_slice(data);
      }
      out
   }

   fn name_table(records: &[(u16, u16, u16, Vec<u8>)]) -> Vec<u8> {
      let mut strings = Vec::new();
      let mut directory = Vec::new();
      let base = 6 + records.len() * 12;
      for (platform, encoding, id, raw) in records {
         directory.extend_from_slice(&platform.to_be_bytes());
         directory.extend_from_slice(&encoding.to_be_bytes());
         directory.extend_from_slice(&0u16.to_be_bytes());
         directory.extend_from_slice(&id.to_be_bytes());
         directory.extend_from_slice(&(raw.len() as u16).to_be_bytes());
         directory.extend_from_slice(&(strings.len() as u16).to_be_bytes());
         strings.extend_from_slice(raw);
      }
      let mut out = Vec::new();
      out.extend_from_slice(&0u16.to_be_bytes());
      out.extend_from_slice(&(records.len() as u16).to_be_bytes());
      out.extend_from_slice(&(base as u16).to_be_bytes());
      out.extend_from_slice(&directory);
      out.extend_from_slice(&strings);
      out
   }

   fn utf16(s: &str) -> Vec<u8> {
      s.encode_utf16().flat_map(u16::to_be_bytes).collect()
   }

   #[test]
   fn config_round_trips_and_skips_junk() {
      let config = FontConfig {
         enabled:       true,
         family:        "JetBrains Mono".to_owned(),
         file:          "fonts/abcd-12.ttf".to_owned(),
         original_name: "JetBrainsMono.ttf".to_owned(),
      };
      assert_eq!(FontConfig::parse(&config.render()), config);
      let parsed = FontConfig::parse("enabled=yes\nfamily=Foo\nfile=../x\n");
      assert_eq!(parsed.family, "Foo");
      assert_eq!(parsed.file, "../x");
      assert!(!parsed.enabled);
   }

   #[test]
   fn names_and_paths() {
      assert!(is_font_name("a.ttf"));
      assert!(is_font_name("a.OTF"));
      assert!(is_font_name("a.ttc"));
      assert!(!is_font_name("a.txt"));
      assert!(!is_font_name("ttf"));
      assert!(contained("fonts/a.ttf"));
      assert!(!contained("/etc/a.ttf"));
      assert!(!contained("fonts/../a.ttf"));
      assert!(!contained("../a.ttf"));
   }

   #[test]
   fn reads_windows_family() {
      let names = name_table(&[(3, 1, 1, utf16("JetBrains Mono"))]);
      let bytes = sfnt(&[(b"name", &names)]);
      assert_eq!(family_of(&bytes).unwrap(), "JetBrains Mono");
   }

   #[test]
   fn prefers_windows_over_mac() {
      let names = name_table(&[
         (1, 0, 1, b"Mac Name".to_vec()),
         (3, 1, 1, utf16("Win Name")),
      ]);
      let bytes = sfnt(&[(b"name", &names)]);
      assert_eq!(family_of(&bytes).unwrap(), "Win Name");
   }

   #[test]
   fn rejects_bad_input() {
      assert!(family_of(b"not a font at all").is_err());
      assert!(family_of(&[]).is_err());
      let no_name = sfnt(&[]);
      assert!(family_of(&no_name).is_err());
   }

   #[test]
   fn truncated_table_is_rejected() {
      let names = name_table(&[(3, 1, 1, utf16("X"))]);
      let mut bytes = sfnt(&[(b"name", &names)]);
      bytes.truncate(20);
      assert!(family_of(&bytes).is_err());
   }
}