//! Keyboard shortcuts in Discord's main window for Desktop Phoenix.
//!
//! Pressing `Ctrl+Shift+C` while Discord Phoenix is focused opens the Gumicord
//! `DevTools` / Runtime Console without a global hotkey that would steal it
//! from browsers or editors, and plugin shortcuts (`phoenix.ui.addShortcut`)
//! come the same way.
//!
//! A `WH_GETMESSAGE` hook on the window's thread sees each key as it leaves
//! the queue. Subclassing the window would need a call on that thread, and
//! `SetWindowSubclass` from any other fails, which left the shortcut unattached.

use std::{
   ffi::c_void,
   ptr,
   sync::atomic::{
      AtomicBool,
      Ordering,
   },
   thread,
   time::Duration,
};

const WM_NULL: u32 = 0x0000;
const WM_KEYDOWN: u32 = 0x0100;
const WM_SYSKEYDOWN: u32 = 0x0104;
const WH_GETMESSAGE: i32 = 3;
const HC_ACTION: i32 = 0;
/// The message is leaving the queue, so each key press is seen once.
const PM_REMOVE: usize = 1;

const VK_CONTROL: i32 = 0x11;
const VK_SHIFT: i32 = 0x10;
const VK_MENU: i32 = 0x12;

static WATCHER_STARTED: AtomicBool = AtomicBool::new(false);

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
   left:   i32,
   top:    i32,
   right:  i32,
   bottom: i32,
}

/// The fields of a Win32 `MSG` the hook reads and rewrites, which open it.
#[repr(C)]
struct Msg {
   hwnd:    *mut c_void,
   message: u32,
   wparam:  usize,
   lparam:  isize,
}

type HookProc = unsafe extern "system" fn(i32, usize, isize) -> isize;

#[link(name = "user32")]
unsafe extern "system" {
   fn EnumWindows(cb: unsafe extern "system" fn(*mut c_void, isize) -> i32, lparam: isize) -> i32;
   fn GetWindowThreadProcessId(hwnd: *mut c_void, pid: *mut u32) -> u32;
   fn IsWindowVisible(hwnd: *mut c_void) -> i32;
   fn GetClassNameW(hwnd: *mut c_void, buf: *mut u16, max: i32) -> i32;
   fn GetClientRect(hwnd: *mut c_void, rect: *mut Rect) -> i32;
   fn GetKeyState(vk: i32) -> i16;
   fn SetWindowsHookExW(id: i32, proc: HookProc, module: *mut c_void, thread: u32) -> *mut c_void;
   fn CallNextHookEx(hook: *mut c_void, code: i32, wparam: usize, lparam: isize) -> isize;
}

#[link(name = "kernel32")]
unsafe extern "system" {
   fn GetCurrentProcessId() -> u32;
}

/// Runs on Discord's UI thread for each message it takes from its queue.
unsafe extern "system" fn key_hook(code: i32, wparam: usize, lparam: isize) -> isize {
   if code == HC_ACTION && wparam == PM_REMOVE && lparam != 0 {
      // SAFETY: for `WH_GETMESSAGE`, `lparam` is the `MSG` being retrieved,
      // which the hook may rewrite before the thread dispatches it.
      let msg = unsafe { &mut *(lparam as *mut Msg) };
      if matches!(msg.message, WM_KEYDOWN | WM_SYSKEYDOWN) && take_key(msg.wparam, msg.lparam) {
         // Taken: Discord gets nothing to dispatch.
         msg.message = WM_NULL;
      }
   }
   // SAFETY: passes the message on to the rest of the thread's hooks.
   unsafe { CallNextHookEx(ptr::null_mut(), code, wparam, lparam) }
}

/// Whether a key press is Sunbird's: `Ctrl+Shift+C`, or a plugin's shortcut.
fn take_key(wparam: usize, lparam: isize) -> bool {
   let repeat = (lparam & 0x4000_0000) != 0;
   // Virtual key codes for letters and digits are their ASCII.
   let Ok(key) = u8::try_from(wparam) else {
      return false;
   };
   if repeat || !key.is_ascii_alphanumeric() {
      return false;
   }
   // SAFETY: reads the calling thread's keyboard state.
   let down = |vk| unsafe { GetKeyState(vk) } < 0;
   let shortcut = crate::Shortcut {
      key,
      ctrl: down(VK_CONTROL),
      shift: down(VK_SHIFT),
      alt: down(VK_MENU),
   };
   if key == b'C' && shortcut.ctrl && shortcut.shift && !shortcut.alt {
      crate::open_devtools();
      return true;
   }
   (shortcut.ctrl || shortcut.alt) && crate::take_shortcut(shortcut)
}

struct FindCtx {
   pid:  u32,
   hwnd: *mut c_void,
}

unsafe extern "system" fn enum_discord_windows(hwnd: *mut c_void, lparam: isize) -> i32 {
   // SAFETY: `lparam` points to `FindCtx` on `find_discord_hwnd`'s stack.
   unsafe {
      let ctx = &mut *(lparam as *mut FindCtx);
      let mut pid = 0u32;
      GetWindowThreadProcessId(hwnd, &raw mut pid);
      if pid != ctx.pid || IsWindowVisible(hwnd) == 0 {
         return 1;
      }
      let mut cls = [0u16; 128];
      let len = GetClassNameW(hwnd, cls.as_mut_ptr(), 128);
      if len > 0 {
         #[expect(clippy::cast_sign_loss, reason = "GetClassNameW length checked > 0")]
         let name = String::from_utf16_lossy(&cls[..len as usize]);
         if name == "GumicordTrayWindow" {
            return 1;
         }
      }
      let mut rect = Rect {
         left:   0,
         top:    0,
         right:  0,
         bottom: 0,
      };
      GetClientRect(hwnd, &raw mut rect);
      if rect.right - rect.left >= 300 && rect.bottom - rect.top >= 200 {
         ctx.hwnd = hwnd;
         return 0;
      }
      1
   }
}

fn find_discord_hwnd() -> *mut c_void {
   // SAFETY: Win32 process ID and EnumWindows with stack-owned `FindCtx`.
   unsafe {
      let mut ctx = FindCtx {
         pid:  GetCurrentProcessId(),
         hwnd: ptr::null_mut(),
      };
      EnumWindows(enum_discord_windows, (&raw mut ctx) as isize);
      ctx.hwnd
   }
}

/// Hooks the thread that owns Discord's main window, once it exists.
fn hook_window_thread() -> bool {
   let found = find_discord_hwnd();
   if found.is_null() {
      return false;
   }
   // SAFETY: `found` is a live window of this process, and a null module is
   // what a thread hook in this process's own code takes.
   let hooked = unsafe {
      let thread = GetWindowThreadProcessId(found, ptr::null_mut());
      thread != 0 && !SetWindowsHookExW(WH_GETMESSAGE, key_hook, ptr::null_mut(), thread).is_null()
   };
   if hooked {
      log::info!("devtools: Ctrl+Shift+C and plugin shortcuts hooked on Discord's window thread");
   }
   hooked
}

/// Starts a background watcher that hooks Discord's main window thread as
/// soon as GPUI opens the window, so `Ctrl+Shift+C` works right away.
pub fn start_window_hook() {
   if WATCHER_STARTED.swap(true, Ordering::AcqRel) {
      return;
   }
   let _ = thread::Builder::new()
      .name("gumicord-hwnd".to_owned())
      .spawn(|| {
         for _ in 0..240 {
            if hook_window_thread() {
               // Windows drops a hook when the thread that set it exits, so
               // this one stays, asleep, for as long as Discord runs.
               loop {
                  thread::park();
               }
            }
            thread::sleep(Duration::from_millis(250));
         }
         log::warn!("devtools: Discord's window never appeared, Ctrl+Shift+C stays off");
      });
}
