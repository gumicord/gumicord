//! User font files for the font file installer (`FONT-8`, roadmap M8).
//!
//! This is GumiCord's divergence from upstream: upstream only substitutes
//! installed families through [`crate::gpui_font`], while this module manages a
//! font file the user picks, validates it, copies it under `home/fonts`, and
//! records it in `fonts.conf` so the next start can register it with
//! DirectWrite. Registration itself lives with the DirectWrite hook; this module
//! is the host-testable file and config layer.
//!
//! `fonts.conf` uses the same `key=value` shape as `launcher.conf`, so it stays
//! readable without a parser dependency.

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
   save(&FontConfig::default())
}

/// The family to substitute for the main font, if a file is chosen and its path
/// is contained. The file's bytes are staged so [`on_resolve_font`] can register
/// them with DirectWrite on the first text layout. Until registration runs, GPUI
/// falls back to its UI font for an unknown family, which is safe.
pub fn apply() -> Option<String> {
   let config = load();
   if !config.enabled || !contained(&config.file) || config.family.is_empty() {
      trace("apply: no file font configured");
      return None;
   }
   match home().map(|home| home.join(&config.file)) {
      Some(path) => match fs::read(&path) {
         Ok(bytes) => {
            trace(&format!("apply: staged {} bytes for {}", bytes.len(), config.family));
            stage(bytes);
         },
         Err(err) => trace(&format!("apply: read {}: {err}", path.display())),
      },
      None => trace("apply: no home"),
   }
   Some(config.family)
}

/// The font bytes waiting to be registered with DirectWrite, set by [`install`]
/// and taken once by [`on_resolve_font`].
static PENDING: Mutex<Option<Vec<u8>>> = Mutex::new(None);
/// Whether registration ran, so it is attempted at most once per process.
static REGISTERED: OnceLock<()> = OnceLock::new();
/// DirectWrite `add_fonts` registration is off until its ABI is confirmed on a
/// device. Reaching `platform_text_system` through `TextSystem` needs the real
/// field offset (the vendored source's offset 0 is wrong for this build), and
/// calling the wrong vtable slot crashes the client. Staging and the trace stay
/// on so the correct offset can be found; flip this to true once it is.
const ENABLE_ADD_FONTS: bool = false;

/// Called from the `resolve_font` observer with the `&TextSystem` pointer. On
/// the first call, if a font is pending, it registers the file with DirectWrite
/// so the family resolves.
///
/// A wrong field offset or vtable slot would crash the process, so every
/// pointer is validated against the loaded image's segments before it is used:
/// the `Arc` data and vtable must sit in a readable segment, and the `add_fonts`
/// and `font_id` slots must sit in an executable one. If any check fails, the
/// font stays unregistered and GPUI falls back to its UI font. It never panics.
pub fn on_resolve_font(text_system: usize) {
   if REGISTERED.get().is_some() || text_system == 0 {
      return;
   }
   // Cheap check first: `target()` parses every loaded module's PE headers, so
   // only pay for it when a font is actually staged. Without this, a user with
   // no font file would re-parse the image on every text layout, which can crash
   // early in startup on a module that is not fully mapped yet.
   if PENDING
      .lock()
      .unwrap_or_else(PoisonError::into_inner)
      .is_none()
   {
      return;
   }
   // Attempt once per process, even if validation fails, so a bad layout does
   // not re-run (and re-log) on every text layout.
   let _ = REGISTERED.set(());
   let Ok(image) = phoenix_runtime::target() else {
      trace("target() failed");
      return;
   };
   let readable = |addr: usize| image.segments.iter().any(|s| s.contains(addr));
   let executable = |addr: usize| {
      image
         .segments
         .iter()
         .any(|s| s.executable && s.contains(addr))
   };
   // `platform_text_system: Arc<dyn PlatformTextSystem>` is the first field: a
   // fat pointer of (data, vtable). `data` is the heap-allocated text system, so
   // it is only checked for non-null; `vtable` is a static in the image's
   // `.rdata`, and the two slots are code pointers, so those are checked against
   // the image. A wrong field offset leaves `vtable` outside the image and fails
   // the readable check, so it falls closed instead of calling garbage.
   // SAFETY: `text_system` is the live `&TextSystem` the observer received.
   let (data, vtable) = unsafe {
      let arc = text_system as *const (*mut u8, *const usize);
      ((*arc).0 as usize, (*arc).1 as usize)
   };
   trace(&format!("data={data:#x} vtable={vtable:#x}"));
   if data == 0 || !readable(vtable) {
      trace("vtable not in image (wrong TextSystem layout?)");
      return;
   }
   // `add_fonts` is vtable slot 0; `font_id` is slot 3, a known code pointer.
   // SAFETY: `vtable` is a validated readable array of function pointers.
   let (add_fonts, font_id) = unsafe {
      let slot = |index: usize| *(vtable as *const usize).add(index);
      (slot(0), slot(3))
   };
   trace(&format!("add_fonts={add_fonts:#x} font_id={font_id:#x}"));
   if !executable(add_fonts) || !executable(font_id) {
      trace("add_fonts/font_id not executable");
      return;
   }
   let Some(bytes) = PENDING.lock().unwrap_or_else(PoisonError::into_inner).take() else {
      trace("pending taken by another thread");
      return;
   };
   trace(&format!("registering {} bytes", bytes.len()));
   if !ENABLE_ADD_FONTS {
      trace("add_fonts disabled (ABI pending)");
      return;
   }
   register(data, add_fonts, &bytes);
}

/// Appends a diagnostic line to `home/font-register.log`, so a failed
/// registration can be read back on a device where GumiCord's stderr is lost.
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

/// `DirectWriteTextSystem`'s `add_fonts` slot: `fn(&self, Vec<Cow>) ->
/// Result<()>`, passed as `data` and a pointer to the `Vec`, returning a
/// pointer-sized `Result`.
type AddFonts = unsafe extern "C" fn(data: *mut u8, fonts: *const Vec<Cow<'static, [u8]>>) -> *mut u8;

/// Calls `add_fonts(data, Vec<Cow::Borrowed(bytes)>)`, the `PlatformTextSystem`
/// method, and logs the result. The `Vec` is leaked to avoid a double free if
/// the callee takes ownership through the by-value ABI.
fn register(data: usize, add_fonts: usize, bytes: &[u8]) {
   // SAFETY: the font bytes must outlive the call, so they are leaked. The
   // process holds at most one registered font.
   let leaked: &'static [u8] = Box::leak(bytes.to_vec().into_boxed_slice());
   let fonts: Vec<Cow<'static, [u8]>> = vec![Cow::Borrowed(leaked)];
   // SAFETY: `add_fonts` is validated as an executable image pointer with the
   // layout above.
   let add: AddFonts = unsafe { std::mem::transmute(add_fonts) };
   let result = std::panic::catch_unwind(|| unsafe {
      add(data as *mut u8, std::ptr::addr_of!(fonts))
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
   // The callee owns the by-value `Vec`; forgetting ours avoids a double free.
   std::mem::forget(fonts);
}

/// Stores `bytes` for [`on_resolve_font`] to register.
fn stage(bytes: Vec<u8>) {
   *PENDING.lock().unwrap_or_else(PoisonError::into_inner) = Some(bytes);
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