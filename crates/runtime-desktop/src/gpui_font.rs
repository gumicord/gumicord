//! Font overrides: Discord's own families swapped for installed ones.
//!
//! GPUI's `TextSystem::resolve_font(&self, font: &Font)` is observed; on entry,
//! before its caches, a `gg sans` or `ABC Ginto` family becomes the main font
//! and `gg sans mono` the code font, so a change shows once text is laid out
//! again. Families the system can't find fall back to its UI font, as GPUI
//! does for any font.
//!
//! `resolve_font` is core GPUI, so the family rewrite is the same on every
//! platform; only the hook differs (x86 `observe` on Windows/Linux, a sunhook
//! `Inline` detour on macOS arm64).

use std::sync::{
   PoisonError,
   RwLock,
};

use crate::gpui::SharedString;

/// The main and code families, empty for Discord's own.
static FONTS: RwLock<(&'static str, &'static str)> = RwLock::new(("", ""));

#[derive(Clone, Copy)]
enum Role {
   Main,
   Mono,
}

impl Role {
   fn of(family: &str) -> Option<Self> {
      if family.starts_with("gg sans mono") {
         Some(Self::Mono)
      } else if family.starts_with("gg sans") || family.starts_with("ABC Ginto") {
         Some(Self::Main)
      } else {
         None
      }
   }
}

/// `SharedString` tags, as [`SharedString`] documents them. Below `STATIC` the
/// tag is the length of text stored inline after it.
const STATIC: u8 = 0x18;
const ARC: u8 = 0x19;

/// The family's text, borrowed from `family`.
///
/// # Safety
///
/// `family` is a live `SharedString`.
unsafe fn text(family: &SharedString) -> Option<&str> {
   let (bytes, len) = match family.tag {
      // `gg sans` and its siblings are short enough to sit inline.
      len @ 0..STATIC => {
         let inline = std::ptr::from_ref(family).cast::<u8>().wrapping_add(1);
         (inline, len.into())
      },
      STATIC => (family.ptr, family.len),
      // SAFETY: an `Arc<str>`'s bytes follow its two counts.
      ARC => (unsafe { family.ptr.add(16) }, family.len),
      _ => return None,
   };
   if bytes.is_null() || len > 256 {
      return None;
   }
   // SAFETY: the string's own bytes, live as long as `family`.
   std::str::from_utf8(unsafe { std::slice::from_raw_parts(bytes, len) }).ok()
}

/// Rewrites `family` (a live `&mut SharedString`) to the role's chosen family.
///
/// # Safety
///
/// `family` points at the `Font.family` field of a live `&Font`.
unsafe fn rewrite(family: *mut SharedString) {
   let fonts = *FONTS.read().unwrap_or_else(PoisonError::into_inner);
   if fonts == ("", "") {
      return;
   }
   // A panic must not unwind into the text system.
   let _ = std::panic::catch_unwind(|| {
      // SAFETY: `family` is a live `Font.family`.
      let Some(role) = (unsafe { text(&*family) }).and_then(Role::of) else {
         return;
      };
      let to = match role {
         Role::Main => fonts.0,
         Role::Mono => fonts.1,
      };
      if to.is_empty() {
         return;
      }
      // SAFETY: the caller's `Font` outlives the call, and a static string
      // needs no drop. An `Arc` family overwritten keeps one count it never
      // gives back, so its bytes live on, bounded by Discord's few families.
      unsafe { family.write(SharedString::from_static(to)) };
   });
}

/// Sets both families, `""` keeping Discord's.
pub fn set(main: &str, mono: &str) {
   let main = crate::gpui::intern_str(main.trim());
   let mono = crate::gpui::intern_str(mono.trim());
   *FONTS.write().unwrap_or_else(PoisonError::into_inner) = (main, mono);
}

pub fn clear() {
   set("", "");
}

pub fn is_supported() -> bool {
   #[cfg(target_arch = "x86_64")]
   {
      hook::installed()
   }
   #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
   {
      machook::installed()
   }
   #[cfg(not(any(
      target_arch = "x86_64",
      all(target_os = "macos", target_arch = "aarch64")
   )))]
   {
      false
   }
}

pub fn install(image: &phoenix_hook::image::Image<'static>) {
   #[cfg(target_arch = "x86_64")]
   {
      hook::install(image);
   }
   #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
   {
      machook::install(image);
   }
}

/// The system font collection's family names, the ones GPUI's DirectWrite
/// text system finds by name, through raw COM vtables.
#[cfg(windows)]
pub mod dwrite {
   type Com = *mut *const usize;

   #[repr(C)]
   struct Guid(u32, u16, u16, [u8; 8]);

   static IID_IDWRITE_FACTORY: Guid = Guid(0xB859_EE5A, 0xD838, 0x4B5B, [
      0xA2, 0xE8, 0x1A, 0xDC, 0x7D, 0x93, 0xDB, 0x48,
   ]);

   #[link(name = "dwrite")]
   unsafe extern "system" {
      fn DWriteCreateFactory(kind: u32, iid: *const Guid, factory: *mut Com) -> i32;
   }

   /// Method `index` of `this`'s vtable, as `F`.
   ///
   /// # Safety
   ///
   /// `this` is a live COM object whose method at `index` has the signature
   /// `F`.
   unsafe fn method<F: Copy>(this: Com, index: usize) -> F {
      // SAFETY: forwarded from the caller; a vtable slot is a function pointer.
      unsafe { std::mem::transmute_copy(&*(*this).add(index)) }
   }

   /// # Safety
   ///
   /// `this` is a live COM object the caller owns a reference to.
   unsafe fn release(this: Com) {
      // SAFETY: `IUnknown::Release` is slot 2 of every COM vtable.
      unsafe { method::<unsafe extern "system" fn(Com) -> u32>(this, 2)(this) };
   }

   /// The `en-us` name of `names`, or its first.
   ///
   /// # Safety
   ///
   /// `names` is a live `IDWriteLocalizedStrings`.
   unsafe fn english(names: Com) -> Option<String> {
      // SAFETY: slots 4, 7 and 8 are `FindLocaleName`, `GetStringLength` and
      // `GetString`, and every buffer holds what they write.
      unsafe {
         let find: unsafe extern "system" fn(Com, *const u16, *mut u32, *mut i32) -> i32 =
            method(names, 4);
         let len: unsafe extern "system" fn(Com, u32, *mut u32) -> i32 = method(names, 7);
         let get: unsafe extern "system" fn(Com, u32, *mut u16, u32) -> i32 = method(names, 8);
         let locale: Vec<u16> = "en-us".encode_utf16().chain([0]).collect();
         let (mut index, mut exists) = (0, 0);
         if find(names, locale.as_ptr(), &raw mut index, &raw mut exists) < 0 || exists == 0 {
            index = 0;
         }
         let mut n = 0;
         if len(names, index, &raw mut n) < 0 {
            return None;
         }
         let mut buf = vec![0u16; n as usize + 1];
         if get(names, index, buf.as_mut_ptr(), n + 1) < 0 {
            return None;
         }
         buf.truncate(n as usize);
         String::from_utf16(&buf).ok()
      }
   }

   /// Installed font families by their English name, sorted.
   pub fn families() -> Vec<String> {
      let mut out = Vec::new();
      let mut factory: Com = std::ptr::null_mut();
      // SAFETY: a shared factory (kind 0) written to `factory` on success.
      if unsafe { DWriteCreateFactory(0, &raw const IID_IDWRITE_FACTORY, &raw mut factory) } < 0
         || factory.is_null()
      {
         return out;
      }
      // SAFETY: the slots are `IDWriteFactory::GetSystemFontCollection` (3),
      // `IDWriteFontCollection::GetFontFamilyCount` (3) and `GetFontFamily`
      // (4), and `IDWriteFontFamily::GetFamilyNames` (6); each object got is
      // released.
      unsafe {
         let collection_of: unsafe extern "system" fn(Com, *mut Com, i32) -> i32 =
            method(factory, 3);
         let mut collection: Com = std::ptr::null_mut();
         if collection_of(factory, &raw mut collection, 0) >= 0 && !collection.is_null() {
            let count: unsafe extern "system" fn(Com) -> u32 = method(collection, 3);
            let family_at: unsafe extern "system" fn(Com, u32, *mut Com) -> i32 =
               method(collection, 4);
            for i in 0..count(collection) {
               let mut family: Com = std::ptr::null_mut();
               if family_at(collection, i, &raw mut family) < 0 || family.is_null() {
                  continue;
               }
               let names_of: unsafe extern "system" fn(Com, *mut Com) -> i32 = method(family, 6);
               let mut names: Com = std::ptr::null_mut();
               if names_of(family, &raw mut names) >= 0 && !names.is_null() {
                  out.extend(english(names));
                  release(names);
               }
               release(family);
            }
            release(collection);
         }
         release(factory);
      }
      // Some fonts name their family with nothing printable.
      out.retain(|name| !name.trim().is_empty());
      out.sort_unstable_by_key(|name| name.to_lowercase());
      out.dedup();
      out
   }
}

#[cfg(target_arch = "x86_64")]
mod hook {
   use std::sync::OnceLock;

   use phoenix_hook::{
      image::Image,
      x86::{
         Observed,
         Regs,
         observe,
      },
   };
   use phoenix_sigs::desktop;

   use super::rewrite;
   use crate::gpui::SharedString;

   static HOOK: OnceLock<Observed> = OnceLock::new();

   pub(super) fn installed() -> bool {
      HOOK.get().is_some()
   }

   pub(super) fn install(image: &Image<'static>) {
      let func = match desktop::resolve_font(image) {
         Ok(func) => func,
         Err(err) => {
            log::warn!("desktop fonts: {err}, fonts disabled");
            return;
         },
      };
      // SAFETY: `resolve_font` found a function start, and `prepare` runs
      // before Discord's render thread exists.
      match unsafe { observe(image, func, on_resolve_font, 0) } {
         Ok(hook) => {
            let _ = HOOK.set(hook);
            log::info!("desktop fonts: observing resolve_font @ {func:#x}");
         },
         Err(err) => log::warn!("desktop fonts: observing resolve_font: {err}"),
      }
   }

   /// `resolve_font(self, font)`: rewrites `font.family`, its first field.
   extern "C" fn on_resolve_font(_: usize, regs: &Regs) {
      let Some(font) = usize::try_from(regs.args()[1]).ok().filter(|&p| p != 0) else {
         return;
      };
      // SAFETY: `resolve_font` received a live `&Font` whose `family` starts it.
      unsafe { rewrite(font as *mut SharedString) };
   }
}

/// macOS arm64: a sunhook `Inline` detour on `resolve_font`.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
mod machook {
   use std::{
      ffi::c_void,
      ptr::NonNull,
      sync::OnceLock,
   };

   use phoenix_hook::{
      Hook,
      Inline,
      image::Image,
   };
   use phoenix_sigs::macos;

   use super::rewrite;
   use crate::gpui::SharedString;

   static HOOK: OnceLock<Inline> = OnceLock::new();

   pub(super) fn installed() -> bool {
      HOOK.get().is_some()
   }

   pub(super) fn install(image: &Image<'static>) {
      let func = match macos::resolve_font(image) {
         Ok(func) => func,
         Err(err) => {
            log::warn!("macos fonts: {err}, fonts disabled");
            return;
         },
      };
      let target = NonNull::new(func as *mut c_void).unwrap();
      let detour = NonNull::new(on_resolve_font as *mut c_void).unwrap();
      // SAFETY: `resolve_font` found a function start, `prepare` runs before
      // Discord's render thread exists, and the detour has the resolve_font ABI.
      match unsafe { Inline::attach(target, detour) } {
         Ok(hook) => {
            let _ = HOOK.set(hook);
            log::info!("macos fonts: observing resolve_font @ {func:#x}");
         },
         Err(err) => log::warn!("macos fonts: observing resolve_font: {err}"),
      }
   }

   /// `resolve_font(self, font)`: rewrites `font.family`, then runs the original.
   extern "C" fn on_resolve_font(this: *mut u8, font: *mut SharedString) -> usize {
      // SAFETY: `resolve_font` received a live `&Font` whose `family` starts it.
      unsafe { rewrite(font) };
      let Some(hook) = HOOK.get() else {
         return 0;
      };
      // SAFETY: the trampoline runs the original resolve_font, which has this
      // ABI (x0 = &self, x1 = &Font, returns FontId in x0).
      let original: extern "C" fn(*mut u8, *mut SharedString) -> usize =
         unsafe { std::mem::transmute(hook.original().as_ptr()) };
      original(this, font)
   }
}