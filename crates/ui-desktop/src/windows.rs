use std::{
   ffi::c_void,
   path::PathBuf,
   ptr,
   sync::{
      Mutex,
      MutexGuard,
      PoisonError,
      atomic::{
         AtomicU32,
         Ordering,
      },
   },
   thread,
};

use crate::{
   DesktopHost,
   Error,
   TrayAction,
};

const CF_UNICODETEXT: u32 = 13;
const GMEM_MOVEABLE: u32 = 0x0002;
const SW_SHOWNORMAL: i32 = 1;

const WM_NULL: u32 = 0x0000;
const WM_DESTROY: u32 = 0x0002;
const WM_COMMAND: u32 = 0x0111;
const WM_USER: u32 = 0x0400;
const WM_TRAY: u32 = WM_USER + 1;
const WM_LBUTTONUP: usize = 0x0202;
const WM_LBUTTONDBLCLK: usize = 0x0203;
const WM_RBUTTONUP: usize = 0x0205;
const NIN_BALLOONUSERCLICK: usize = 0x0405;

const NIM_ADD: u32 = 0x0000_0000;
const NIM_MODIFY: u32 = 0x0000_0001;
const NIM_DELETE: u32 = 0x0000_0002;
const NIF_MESSAGE: u32 = 0x0000_0001;
const NIF_ICON: u32 = 0x0000_0002;
const NIF_TIP: u32 = 0x0000_0004;
const NIF_INFO: u32 = 0x0000_0010;
const NIIF_USER: u32 = 0x0000_0004;

const MF_STRING: u32 = 0x0000_0000;
const MF_SEPARATOR: u32 = 0x0000_0800;
const TPM_RIGHTBUTTON: u32 = 0x0002;
const TPM_NONOTIFY: u32 = 0x0080;
const TPM_RETURNCMD: u32 = 0x0100;

const ID_OPEN_DEVTOOLS: usize = 1006;
const ID_RELOAD_ALL: usize = 1002;
const ID_CHECK_UPDATES: usize = 1003;
const ID_COPY_URL: usize = 1004;
const ID_OPEN_PLUGINS: usize = 1005;

const IDI_APPLICATION: usize = 32512;
const TRAY_UID: u32 = 0x5342_5244; // "SBRD"
const BI_RGB: u32 = 0;
const DIB_RGB_COLORS: u32 = 0;

static TRAY: Mutex<Tray> = Mutex::new(Tray::Idle(Vec::new()));
static TASKBAR_CREATED_MSG: AtomicU32 = AtomicU32::new(0);

/// Balloons wait in `Idle` and `Starting` until the icon is up. The handles
/// are kept as addresses so the state is `Send`.
enum Tray {
   Idle(Vec<(String, String)>),
   Starting(Vec<(String, String)>),
   Ready { hwnd: usize, icon: usize },
   Gone,
}

fn tray() -> MutexGuard<'static, Tray> {
   TRAY.lock().unwrap_or_else(PoisonError::into_inner)
}

#[repr(C)]
struct WndClassExW {
   cb_size:    u32,
   style:      u32,
   wnd_proc:   unsafe extern "system" fn(*mut c_void, u32, usize, isize) -> isize,
   cls_extra:  i32,
   wnd_extra:  i32,
   instance:   *mut c_void,
   icon:       *mut c_void,
   cursor:     *mut c_void,
   background: *mut c_void,
   menu_name:  *const u16,
   class_name: *const u16,
   icon_sm:    *mut c_void,
}

#[repr(C)]
struct Point {
   x: i32,
   y: i32,
}

#[repr(C)]
struct Msg {
   hwnd:    *mut c_void,
   message: u32,
   wparam:  usize,
   lparam:  isize,
   time:    u32,
   pt:      Point,
}

#[repr(C)]
struct NotifyIconDataW {
   cb_size:              u32,
   hwnd:                 *mut c_void,
   u_id:                 u32,
   u_flags:              u32,
   u_callback_message:   u32,
   h_icon:               *mut c_void,
   sz_tip:               [u16; 128],
   dw_state:             u32,
   dw_state_mask:        u32,
   sz_info:              [u16; 256],
   u_timeout_or_version: u32,
   sz_info_title:        [u16; 64],
   dw_info_flags:        u32,
   guid_item:            [u8; 16],
   h_balloon_icon:       *mut c_void,
}

#[repr(C)]
#[expect(clippy::struct_field_names, reason = "Win32's BITMAPINFOHEADER names")]
struct BitmapInfoHeader {
   bi_size:          u32,
   bi_width:         i32,
   bi_height:        i32,
   bi_planes:        u16,
   bi_bit_count:     u16,
   bi_compression:   u32,
   bi_size_image:    u32,
   bi_x_pels:        i32,
   bi_y_pels:        i32,
   bi_clr_used:      u32,
   bi_clr_important: u32,
}

#[repr(C)]
struct IconInfo {
   f_icon:    i32,
   x_hotspot: u32,
   y_hotspot: u32,
   hbm_mask:  *mut c_void,
   hbm_color: *mut c_void,
}

#[link(name = "user32")]
unsafe extern "system" {
   fn OpenClipboard(hwnd: *mut c_void) -> i32;
   fn CloseClipboard() -> i32;
   fn EmptyClipboard() -> i32;
   fn SetClipboardData(format: u32, mem: *mut c_void) -> *mut c_void;
   fn RegisterClassExW(cls: *const WndClassExW) -> u16;
   fn RegisterWindowMessageW(name: *const u16) -> u32;
   fn CreateWindowExW(
      ex_style: u32,
      class_name: *const u16,
      window_name: *const u16,
      style: u32,
      x: i32,
      y: i32,
      width: i32,
      height: i32,
      parent: *mut c_void,
      menu: *mut c_void,
      instance: *mut c_void,
      param: *mut c_void,
   ) -> *mut c_void;
   fn DestroyWindow(hwnd: *mut c_void) -> i32;
   fn DefWindowProcW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> isize;
   fn GetMessageW(msg: *mut Msg, hwnd: *mut c_void, min: u32, max: u32) -> i32;
   fn TranslateMessage(msg: *const Msg) -> i32;
   fn DispatchMessageW(msg: *const Msg) -> isize;
   fn PostMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> i32;
   fn LoadIconW(instance: *mut c_void, name: *const u16) -> *mut c_void;
   fn CreateIconIndirect(info: *mut IconInfo) -> *mut c_void;
   fn DestroyIcon(icon: *mut c_void) -> i32;
   fn CreatePopupMenu() -> *mut c_void;
   fn AppendMenuW(menu: *mut c_void, flags: u32, id: usize, item: *const u16) -> i32;
   fn SetMenuDefaultItem(menu: *mut c_void, item: u32, by_pos: u32) -> i32;
   fn TrackPopupMenu(
      menu: *mut c_void,
      flags: u32,
      x: i32,
      y: i32,
      reserved: i32,
      hwnd: *mut c_void,
      rect: *const c_void,
   ) -> i32;
   fn DestroyMenu(menu: *mut c_void) -> i32;
   fn GetCursorPos(pt: *mut Point) -> i32;
   fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
   fn PostQuitMessage(code: i32);
   fn MessageBoxW(hwnd: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
}

#[link(name = "gdi32")]
unsafe extern "system" {
   fn CreateDIBSection(
      hdc: *mut c_void,
      bmi: *const BitmapInfoHeader,
      usage: u32,
      bits: *mut *mut c_void,
      section: *mut c_void,
      offset: u32,
   ) -> *mut c_void;
   fn CreateBitmap(
      width: i32,
      height: i32,
      planes: u32,
      bit_count: u32,
      bits: *const c_void,
   ) -> *mut c_void;
   fn DeleteObject(obj: *mut c_void) -> i32;
}

#[link(name = "kernel32")]
unsafe extern "system" {
   fn GlobalAlloc(flags: u32, bytes: usize) -> *mut c_void;
   fn GlobalLock(mem: *mut c_void) -> *mut c_void;
   fn GlobalUnlock(mem: *mut c_void) -> i32;
   fn GlobalFree(mem: *mut c_void) -> *mut c_void;
   fn GetModuleHandleW(name: *const u16) -> *mut c_void;
   fn GetCurrentProcessId() -> u32;
}

#[link(name = "shell32")]
unsafe extern "system" {
   fn ShellExecuteW(
      hwnd: *mut c_void,
      operation: *const u16,
      file: *const u16,
      parameters: *const u16,
      directory: *const u16,
      show_cmd: i32,
   ) -> isize;
   fn Shell_NotifyIconW(message: u32, data: *mut NotifyIconDataW) -> i32;
}

#[link(name = "ole32")]
unsafe extern "system" {
   fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
   fn CoUninitialize();
}

#[repr(C)]
struct OpenFileNameW {
   l_struct_size:       u32,
   hwnd_owner:          *mut c_void,
   h_instance:          *mut c_void,
   lpstr_filter:        *const u16,
   lpstr_custom_filter: *mut u16,
   n_max_cust_filter:   u32,
   n_filter_index:      u32,
   lpstr_file:          *mut u16,
   n_max_file:          u32,
   lpstr_file_title:    *mut u16,
   n_max_file_title:    u32,
   lpstr_initial_dir:   *const u16,
   lpstr_title:         *const u16,
   flags:               u32,
   n_file_offset:       u16,
   n_file_extension:    u16,
   lpstr_def_ext:       *const u16,
   l_cust_data:         isize,
   lpfn_hook:           *const c_void,
   lp_template_name:    *const u16,
   pv_reserved:         *mut c_void,
   dw_reserved:         u32,
   flags_ex:            u32,
}

#[link(name = "comdlg32")]
unsafe extern "system" {
   fn GetOpenFileNameW(ofn: *mut OpenFileNameW) -> i32;
}

const OFN_PATHMUSTEXIST: u32 = 0x0000_0800;
const OFN_FILEMUSTEXIST: u32 = 0x0000_1000;
const OFN_NOCHANGEDIR: u32 = 0x0000_0008;
const OFN_EXPLORER: u32 = 0x0008_0000;

fn wide(text: &str) -> Vec<u16> {
   text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn fill_wide<const N: usize>(dst: &mut [u16; N], text: &str) {
   dst.fill(0);
   for (slot, unit) in dst
      .iter_mut()
      .take(N.saturating_sub(1))
      .zip(text.encode_utf16())
   {
      *slot = unit;
   }
}

fn os_err(context: &str) -> Error {
   Error::Platform {
      message: format!("{context}: {}", std::io::Error::last_os_error()),
   }
}

/// Builds a crisp 32×32 ARGB Gumicord amber emblem icon for the system tray.
unsafe fn create_gumicord_icon() -> *mut c_void {
   const SIZE: i32 = 32;
   #[expect(
      clippy::cast_possible_truncation,
      reason = "BITMAPINFOHEADER is 40 bytes"
   )]
   let bmi = BitmapInfoHeader {
      bi_size:          size_of::<BitmapInfoHeader>() as u32,
      bi_width:         SIZE,
      bi_height:        -SIZE, // top-down DIB
      bi_planes:        1,
      bi_bit_count:     32,
      bi_compression:   BI_RGB,
      bi_size_image:    0,
      bi_x_pels:        0,
      bi_y_pels:        0,
      bi_clr_used:      0,
      bi_clr_important: 0,
   };
   let mut bits: *mut c_void = ptr::null_mut();
   // SAFETY: Win32 GDI DIB creation and icon assembly; temporary bitmaps are
   // deleted.
   unsafe {
      let color = CreateDIBSection(
         ptr::null_mut(),
         &raw const bmi,
         DIB_RGB_COLORS,
         &raw mut bits,
         ptr::null_mut(),
         0,
      );
      if color.is_null() || bits.is_null() {
         return LoadIconW(ptr::null_mut(), IDI_APPLICATION as *const u16);
      }
      let pixels = std::slice::from_raw_parts_mut(bits.cast::<u32>(), (SIZE * SIZE) as usize);
      for y in 0..SIZE {
         for x in 0..SIZE {
            let dx = f32::from(i16::try_from(x).unwrap_or(0)) - 15.5;
            let dy = f32::from(i16::try_from(y).unwrap_or(0)) - 15.5;
            let dist = dx.hypot(dy);
            // Outer dark charcoal ring, rich amber sun body, bright gold core.
            let pixel = if dist <= 5.5 {
               0xFFFF_F3B0 // warm bright core (BGRA: 0xAARRGGBB in little-endian u32)
            } else if dist <= 12.5 {
               0xFFF5_9E0B // Gumicord amber
            } else if dist <= 14.5 {
               0xFF1E_1F22 // dark Discord surface border
            } else {
               0x0000_0000 // transparent
            };
            #[expect(clippy::cast_sign_loss, reason = "x and y are in 0..SIZE")]
            let index = (y * SIZE + x) as usize;
            pixels[index] = pixel;
         }
      }
      let mask_bytes = [0u8; (SIZE * SIZE / 8) as usize];
      let mask = CreateBitmap(SIZE, SIZE, 1, 1, mask_bytes.as_ptr().cast());
      let mut info = IconInfo {
         f_icon:    1,
         x_hotspot: 0,
         y_hotspot: 0,
         hbm_mask:  mask,
         hbm_color: color,
      };
      let icon = CreateIconIndirect(&raw mut info);
      DeleteObject(color);
      if !mask.is_null() {
         DeleteObject(mask);
      }
      if icon.is_null() {
         LoadIconW(ptr::null_mut(), IDI_APPLICATION as *const u16)
      } else {
         icon
      }
   }
}

fn tray_uid() -> u32 {
   // SAFETY: GetCurrentProcessId has no preconditions.
   TRAY_UID ^ unsafe { GetCurrentProcessId() }
}

fn empty_nid(hwnd: *mut c_void) -> NotifyIconDataW {
   #[expect(
      clippy::cast_possible_truncation,
      reason = "NOTIFYICONDATAW is 976 bytes"
   )]
   let cb_size = size_of::<NotifyIconDataW>() as u32;
   NotifyIconDataW {
      cb_size,
      hwnd,
      u_id: tray_uid(),
      u_flags: 0,
      u_callback_message: WM_TRAY,
      h_icon: ptr::null_mut(),
      sz_tip: [0; 128],
      dw_state: 0,
      dw_state_mask: 0,
      sz_info: [0; 256],
      u_timeout_or_version: 5000,
      sz_info_title: [0; 64],
      dw_info_flags: 0,
      guid_item: [0; 16],
      h_balloon_icon: ptr::null_mut(),
   }
}

unsafe fn add_tray_icon(hwnd: *mut c_void, icon: *mut c_void) -> bool {
   let mut nid = empty_nid(hwnd);
   nid.u_flags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
   nid.h_icon = icon;
   fill_wide(&mut nid.sz_tip, "Gumicord — Click for DevTools");
   // SAFETY: `hwnd` and `icon` are live Win32 handles on the tray thread.
   unsafe { Shell_NotifyIconW(NIM_ADD, &raw mut nid) != 0 }
}

fn start_tray() {
   crate::webview::start_window_hook();
   {
      let mut state = tray();
      let Tray::Idle(pending) = &mut *state else {
         return;
      };
      *state = Tray::Starting(std::mem::take(pending));
   }
   let _ = thread::Builder::new()
      .name("gumicord-tray".to_owned())
      .spawn(run_tray_loop);
}

fn run_tray_loop() {
   let class_name = wide("GumicordTrayWindow");
   let title = wide("Gumicord");
   let taskbar_msg_name = wide("TaskbarCreated");
   // SAFETY: Win32 hidden message window, hotkey, and tray registration on
   // dedicated thread.
   unsafe {
      let taskbar_msg = RegisterWindowMessageW(taskbar_msg_name.as_ptr());
      TASKBAR_CREATED_MSG.store(taskbar_msg, Ordering::Release);

      let instance = GetModuleHandleW(ptr::null());
      #[expect(clippy::cast_possible_truncation, reason = "WNDCLASSEXW is 80 bytes")]
      let cb_size = size_of::<WndClassExW>() as u32;
      let cls = WndClassExW {
         cb_size,
         style: 0,
         wnd_proc: tray_wnd_proc,
         cls_extra: 0,
         wnd_extra: 0,
         instance,
         icon: ptr::null_mut(),
         cursor: ptr::null_mut(),
         background: ptr::null_mut(),
         menu_name: ptr::null(),
         class_name: class_name.as_ptr(),
         icon_sm: ptr::null_mut(),
      };
      if RegisterClassExW(&raw const cls) == 0 {
         log::debug!("tray: RegisterClassExW returned 0 (may already exist)");
      }

      let hwnd = CreateWindowExW(
         0,
         class_name.as_ptr(),
         title.as_ptr(),
         0,
         0,
         0,
         0,
         0,
         ptr::null_mut(),
         ptr::null_mut(),
         instance,
         ptr::null_mut(),
      );
      if hwnd.is_null() {
         log::warn!(
            "tray: CreateWindowExW failed: {}",
            std::io::Error::last_os_error()
         );
         *tray() = Tray::Gone;
         return;
      }

      let icon = create_gumicord_icon();
      if !add_tray_icon(hwnd, icon) {
         log::warn!("tray: Shell_NotifyIconW(NIM_ADD) failed");
         *tray() = Tray::Gone;
         DestroyWindow(hwnd);
         DestroyIcon(icon);
         return;
      }

      // Flush any startup notifications queued before the tray HWND was ready.
      let before = std::mem::replace(&mut *tray(), Tray::Ready {
         hwnd: hwnd as usize,
         icon: icon as usize,
      });
      let pending = match before {
         Tray::Idle(pending) | Tray::Starting(pending) => pending,
         Tray::Ready { .. } | Tray::Gone => Vec::new(),
      };
      for (t, b) in pending {
         send_balloon(hwnd, icon, &t, &b);
      }

      let mut msg = Msg {
         hwnd:    ptr::null_mut(),
         message: 0,
         wparam:  0,
         lparam:  0,
         time:    0,
         pt:      Point { x: 0, y: 0 },
      };
      while GetMessageW(&raw mut msg, ptr::null_mut(), 0, 0) > 0 {
         TranslateMessage(&raw const msg);
         DispatchMessageW(&raw const msg);
      }

      *tray() = Tray::Gone;
      let mut del = empty_nid(hwnd);
      Shell_NotifyIconW(NIM_DELETE, &raw mut del);
      DestroyIcon(icon);
   }
}

fn send_balloon(hwnd: *mut c_void, icon: *mut c_void, title: &str, body: &str) {
   let mut nid = empty_nid(hwnd);
   nid.u_flags = NIF_INFO;
   nid.dw_info_flags = NIIF_USER;
   nid.h_balloon_icon = icon;
   fill_wide(&mut nid.sz_info_title, title);
   fill_wide(&mut nid.sz_info, body);
   // SAFETY: `hwnd` is a live tray window registered via NIM_ADD.
   unsafe {
      Shell_NotifyIconW(NIM_MODIFY, &raw mut nid);
   }
}

fn balloon(title: &str, body: &str) {
   let mut state = tray();
   let (hwnd, icon) = match &mut *state {
      Tray::Idle(pending) | Tray::Starting(pending) => {
         if pending.len() < 8 {
            pending.push((title.to_owned(), body.to_owned()));
         }
         return;
      },
      Tray::Ready { hwnd, icon } => (*hwnd, *icon),
      Tray::Gone => return,
   };
   drop(state);
   send_balloon(hwnd as *mut c_void, icon as *mut c_void, title, body);
}

fn run_menu_action(cmd: usize) {
   let action = match cmd {
      ID_OPEN_DEVTOOLS => TrayAction::OpenDevtools,
      ID_RELOAD_ALL => TrayAction::ReloadAll,
      ID_CHECK_UPDATES => TrayAction::CheckUpdates,
      ID_COPY_URL => TrayAction::CopyUrl,
      ID_OPEN_PLUGINS => TrayAction::OpenPlugins,
      _ => return,
   };
   action.run();
}

unsafe extern "system" fn tray_wnd_proc(
   hwnd: *mut c_void,
   msg: u32,
   wparam: usize,
   lparam: isize,
) -> isize {
   let taskbar_msg = TASKBAR_CREATED_MSG.load(Ordering::Acquire);
   if taskbar_msg != 0 && msg == taskbar_msg {
      let icon = match *tray() {
         Tray::Ready { icon, .. } => icon as *mut c_void,
         Tray::Idle(_) | Tray::Starting(_) | Tray::Gone => return 0,
      };
      // SAFETY: re-registering tray icon after explorer.exe restart.
      unsafe { add_tray_icon(hwnd, icon) };
      return 0;
   }

   match msg {
      WM_TRAY => {
         #[expect(
            clippy::cast_sign_loss,
            reason = "Win32 tray event code sits in low bits of lparam"
         )]
         let event = (lparam as usize) & 0xFFFF;
         match event {
            WM_LBUTTONUP | WM_LBUTTONDBLCLK | NIN_BALLOONUSERCLICK => crate::open_devtools(),
            WM_RBUTTONUP => {
               // SAFETY: Win32 popup menu owned and destroyed in this scope.
               unsafe {
                  let menu = CreatePopupMenu();
                  if !menu.is_null() {
                     let devtools_lbl = wide("Open DevTools\tCtrl+Shift+C");
                     let reload_lbl = wide("Reload All Plugins");
                     let update_lbl = wide("Check for Updates");
                     let copy_lbl = wide("Copy DevTools URL");
                     let folder_lbl = wide("Open Plugins Folder");

                     AppendMenuW(menu, MF_STRING, ID_OPEN_DEVTOOLS, devtools_lbl.as_ptr());
                     AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                     AppendMenuW(menu, MF_STRING, ID_RELOAD_ALL, reload_lbl.as_ptr());
                     AppendMenuW(menu, MF_STRING, ID_CHECK_UPDATES, update_lbl.as_ptr());
                     AppendMenuW(menu, MF_SEPARATOR, 0, ptr::null());
                     AppendMenuW(menu, MF_STRING, ID_COPY_URL, copy_lbl.as_ptr());
                     AppendMenuW(menu, MF_STRING, ID_OPEN_PLUGINS, folder_lbl.as_ptr());
                     SetMenuDefaultItem(menu, 0, 1);

                     let mut pt = Point { x: 0, y: 0 };
                     GetCursorPos(&raw mut pt);
                     SetForegroundWindow(hwnd);
                     let cmd = TrackPopupMenu(
                        menu,
                        TPM_RIGHTBUTTON | TPM_NONOTIFY | TPM_RETURNCMD,
                        pt.x,
                        pt.y,
                        0,
                        hwnd,
                        ptr::null(),
                     );
                     // Required per MSDN KB135788 so clicking outside dismisses the menu cleanly.
                     PostMessageW(hwnd, WM_NULL, 0, 0);
                     DestroyMenu(menu);
                     #[expect(clippy::cast_sign_loss, reason = "menu command ids are positive")]
                     if cmd > 0 {
                        run_menu_action(cmd as usize);
                     }
                  }
               }
            },
            _ => {},
         }
         0
      },
      WM_COMMAND => {
         run_menu_action(wparam & 0xFFFF);
         0
      },
      WM_DESTROY => {
         // SAFETY: standard Win32 WM_DESTROY handler.
         unsafe { PostQuitMessage(0) };
         0
      },
      _ => {
         // SAFETY: delegate unhandled messages to DefWindowProcW.
         unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
      },
   }
}

fn copy(text: &str) -> Result<(), Error> {
   let units = wide(text);
   let bytes = units.len() * size_of::<u16>();

   // SAFETY: Win32 clipboard APIs with checked return values; memory is freed
   // on any error before SetClipboardData takes ownership.
   unsafe {
      if OpenClipboard(ptr::null_mut()) == 0 {
         return Err(os_err("OpenClipboard"));
      }
      if EmptyClipboard() == 0 {
         let err = os_err("EmptyClipboard");
         CloseClipboard();
         return Err(err);
      }
      let mem = GlobalAlloc(GMEM_MOVEABLE, bytes);
      if mem.is_null() {
         let err = os_err("GlobalAlloc");
         CloseClipboard();
         return Err(err);
      }
      let locked = GlobalLock(mem);
      if locked.is_null() {
         let err = os_err("GlobalLock");
         GlobalFree(mem);
         CloseClipboard();
         return Err(err);
      }
      ptr::copy_nonoverlapping(units.as_ptr(), locked.cast::<u16>(), units.len());
      GlobalUnlock(mem);
      if SetClipboardData(CF_UNICODETEXT, mem).is_null() {
         let err = os_err("SetClipboardData");
         GlobalFree(mem);
         CloseClipboard();
         return Err(err);
      }
      CloseClipboard();
   }
   Ok(())
}

/// Opens `target` from a thread of its own. `ShellExecuteW` pumps window
/// messages while it works, and from Discord's UI thread in the middle of an
/// event (the `DevTools` shortcut, a link) that pump re-enters GPUI, which
/// panics on the `App` it already borrowed and takes Discord down.
fn open(target: &str) -> Result<(), Error> {
   let target = target.to_owned();
   std::thread::Builder::new()
      .name("sunbird-open".to_owned())
      .spawn(move || {
         // The target is not logged: the DevTools URL carries the debug
         // shell's token.
         if let Err(err) = shell_open(&target) {
            log::warn!("open: {err}");
         }
      })
      .map(drop)
      .map_err(|err| {
         Error::Platform {
            message: format!("open: {err}"),
         }
      })
}

/// `ShellExecuteW` with COM set up first, as it needs for the shell
/// extensions it may hand `target` to.
fn shell_open(target: &str) -> Result<(), Error> {
   /// `COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE`.
   const COINIT: u32 = 0x2 | 0x4;
   // SAFETY: initializes COM for this new thread only, and is undone below
   // when it succeeded.
   let com = unsafe { CoInitializeEx(ptr::null_mut(), COINIT) } >= 0;
   let opened = shell_execute(target);
   if com {
      // SAFETY: pairs the successful `CoInitializeEx` above on this thread.
      unsafe { CoUninitialize() };
   }
   opened
}

fn shell_execute(target: &str) -> Result<(), Error> {
   let op = wide("open");
   let target = wide(target);
   // SAFETY: NUL-terminated UTF-16 strings passed to ShellExecuteW.
   let result = unsafe {
      ShellExecuteW(
         ptr::null_mut(),
         op.as_ptr(),
         target.as_ptr(),
         ptr::null(),
         ptr::null(),
         SW_SHOWNORMAL,
      )
   };
   if result <= 32 {
      return Err(Error::Platform {
         message: format!("ShellExecuteW failed with code {result}"),
      });
   }
   Ok(())
}

/// Opens the native Windows file picker filtered to `.js` plugin bundles.
fn pick_js_path() -> Option<PathBuf> {
   pick_path(
      "JavaScript Plugins (*.js)\0*.js\0All Files (*.*)\0*.*\0\0",
      "Install Gumicord Plugin (.js)",
      "js",
   )
}

/// Opens the native Windows file picker filtered to font files.
fn pick_font_path() -> Option<PathBuf> {
   pick_path(
      "Fonts (*.ttf;*.otf;*.ttc;*.otc)\0*.ttf;*.otf;*.ttc;*.otc\0All Files (*.*)\0*.*\0\0",
      "Choose a Gumicord Font",
      "ttf",
   )
}

/// The cursor's screen position.
fn cursor_pos() -> Option<(i32, i32)> {
   let mut point = Point { x: 0, y: 0 };
   // SAFETY: `point` is a valid `POINT` outliving the call.
   if unsafe { GetCursorPos(&raw mut point) } != 0 {
      Some((point.x, point.y))
   } else {
      None
   }
}

/// Temporary dev tool: Ctrl+Alt+C copies the cursor's screen position to the
/// clipboard, for placing the font dropdown.
#[cfg(windows)]
fn spawn_cursor_copy_hotkey() {
   #[link(name = "user32")]
   unsafe extern "system" {
      fn GetAsyncKeyState(vkey: i32) -> i16;
   }
   const VK_CONTROL: i32 = 0x11;
   const VK_MENU: i32 = 0x12;
   const VK_C: i32 = 0x43;
   fn pressed(key: i32) -> bool {
      (unsafe { GetAsyncKeyState(key) }) as u16 & 0x8000 != 0
   }
   let _ = std::thread::Builder::new()
      .name("gumicord-coord".to_owned())
      .spawn(|| {
         while pressed(VK_C) {
            std::thread::sleep(std::time::Duration::from_millis(50));
         }
         loop {
            if pressed(VK_CONTROL) && pressed(VK_MENU) && pressed(VK_C) {
               if let Some((x, y)) = cursor_pos() {
                  let text = format!("{x},{y}");
                  let _ = crate::copy(&text);
                  crate::toast(&format!("Cursor: {text}"));
               }
               while pressed(VK_C) {
                  std::thread::sleep(std::time::Duration::from_millis(50));
               }
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
         }
      });
}

/// A native open-file dialog with `filter`, `title`, and `def_ext`.
fn pick_path(filter: &str, title: &str, def_ext: &str) -> Option<PathBuf> {
   let mut file_buf = vec![0u16; 32_768];
   let filter: Vec<u16> = filter.encode_utf16().collect();
   let title = wide(title);
   let def_ext = wide(def_ext);
   #[expect(
      clippy::cast_possible_truncation,
      reason = "OPENFILENAMEW is 152 bytes"
   )]
   let mut ofn = OpenFileNameW {
      l_struct_size:       size_of::<OpenFileNameW>() as u32,
      hwnd_owner:          ptr::null_mut(),
      h_instance:          ptr::null_mut(),
      lpstr_filter:        filter.as_ptr(),
      lpstr_custom_filter: ptr::null_mut(),
      n_max_cust_filter:   0,
      n_filter_index:      1,
      lpstr_file:          file_buf.as_mut_ptr(),
      n_max_file:          u32::try_from(file_buf.len()).unwrap_or(32_768),
      lpstr_file_title:    ptr::null_mut(),
      n_max_file_title:    0,
      lpstr_initial_dir:   ptr::null(),
      lpstr_title:         title.as_ptr(),
      flags:               OFN_PATHMUSTEXIST | OFN_FILEMUSTEXIST | OFN_NOCHANGEDIR | OFN_EXPLORER,
      n_file_offset:       0,
      n_file_extension:    0,
      lpstr_def_ext:       def_ext.as_ptr(),
      l_cust_data:         0,
      lpfn_hook:           ptr::null(),
      lp_template_name:    ptr::null(),
      pv_reserved:         ptr::null_mut(),
      dw_reserved:         0,
      flags_ex:            0,
   };
   // SAFETY: all pointers in `ofn` stay valid for the duration of the modal
   // `GetOpenFileNameW` call.
   if unsafe { GetOpenFileNameW(&raw mut ofn) } == 0 {
      return None;
   }
   let nul = file_buf
      .iter()
      .position(|&c| c == 0)
      .unwrap_or(file_buf.len());
   Some(PathBuf::from(String::from_utf16_lossy(&file_buf[..nul])))
}

/// `MB_SETFOREGROUND | MB_TOPMOST`, so a box opened from a worker thread
/// shows over Discord instead of behind it.
const MB_FRONT: u32 = 0x0001_0000 | 0x0004_0000;
const MB_ICONWARNING: u32 = 0x30;
const MB_YESNO: u32 = 0x4;
const IDYES: i32 = 6;

fn message_box(title: &str, body: &str, kind: u32) -> i32 {
   let (title, body) = (wide(title), wide(body));
   // SAFETY: both strings are NUL-terminated and outlive the call.
   unsafe {
      MessageBoxW(
         ptr::null_mut(),
         body.as_ptr(),
         title.as_ptr(),
         kind | MB_FRONT,
      )
   }
}

/// `HKEY_CURRENT_USER`, a sign-extended predefined handle.
const HKEY_CURRENT_USER: isize = 0x8000_0001_u32.cast_signed() as isize;
const KEY_SET_VALUE: u32 = 0x0002;
const REG_SZ: u32 = 1;
const ERROR_FILE_NOT_FOUND: i32 = 2;
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "gumicord";

#[link(name = "advapi32")]
unsafe extern "system" {
   fn RegCreateKeyExW(
      key: isize,
      sub_key: *const u16,
      reserved: u32,
      class: *const u16,
      options: u32,
      desired: u32,
      security: *const c_void,
      result: *mut isize,
      disposition: *mut u32,
   ) -> i32;
   fn RegSetValueExW(
      key: isize,
      name: *const u16,
      reserved: u32,
      kind: u32,
      data: *const u8,
      len: u32,
   ) -> i32;
   fn RegDeleteValueW(key: isize, name: *const u16) -> i32;
   fn RegCloseKey(key: isize) -> i32;
}

/// `%LOCALAPPDATA%\gumicord\gumicord.exe`, or the launcher that started this
/// Discord when it is an installed `gumicord.exe`.
fn launcher() -> Option<PathBuf> {
   let started = std::env::var_os("GUMICORD_RESTART_EXE")
      .map(PathBuf::from)
      .filter(|path| {
         path.is_file()
            && path
               .file_name()
               .is_some_and(|name| name.eq_ignore_ascii_case("gumicord.exe"))
      });
   started.or_else(|| {
      let installed = PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
         .join("gumicord")
         .join("gumicord.exe");
      installed.is_file().then_some(installed)
   })
}

fn set_autostart(enabled: bool) -> Result<(), Error> {
   use std::os::windows::ffi::OsStrExt as _;

   let command = if enabled {
      let launcher = launcher().ok_or_else(|| {
         Error::Platform {
            message: "the Gumicord launcher is not installed".to_owned(),
         }
      })?;
      let quoted = format!("\"{}\"", launcher.display());
      Some(
         std::ffi::OsStr::new(&quoted)
            .encode_wide()
            .chain([0])
            .collect::<Vec<u16>>(),
      )
   } else {
      None
   };
   let reg_err = |what: &str, code: i32| {
      Error::Platform {
         message: format!("{what}: {}", std::io::Error::from_raw_os_error(code)),
      }
   };
   let (sub_key, name) = (wide(RUN_KEY), wide(RUN_VALUE));
   let mut key = 0;
   // SAFETY: `sub_key` is NUL-terminated and `key` receives the opened handle.
   let opened = unsafe {
      RegCreateKeyExW(
         HKEY_CURRENT_USER,
         sub_key.as_ptr(),
         0,
         ptr::null(),
         0,
         KEY_SET_VALUE,
         ptr::null(),
         &raw mut key,
         ptr::null_mut(),
      )
   };
   if opened != 0 {
      return Err(reg_err("RegCreateKeyExW", opened));
   }
   let result = command.as_ref().map_or_else(
      || {
         // SAFETY: `key` is open for setting values and `name` is
         // NUL-terminated.
         let deleted = unsafe { RegDeleteValueW(key, name.as_ptr()) };
         if deleted == 0 || deleted == ERROR_FILE_NOT_FOUND {
            Ok(())
         } else {
            Err(reg_err("RegDeleteValueW", deleted))
         }
      },
      |command| {
         let len = u32::try_from(size_of_val(command.as_slice())).unwrap_or(u32::MAX);
         // SAFETY: `key` is open for setting values and `command` is a
         // NUL-terminated UTF-16 string of `len` bytes.
         let set =
            unsafe { RegSetValueExW(key, name.as_ptr(), 0, REG_SZ, command.as_ptr().cast(), len) };
         if set == 0 {
            Ok(())
         } else {
            Err(reg_err("RegSetValueExW", set))
         }
      },
   );
   // SAFETY: opened above and closed once.
   unsafe { RegCloseKey(key) };
   result
}

pub struct Host;

impl DesktopHost for Host {
   fn alert(title: &str, body: &str) {
      message_box(title, body, MB_ICONWARNING);
   }

   fn confirm(title: &str, body: &str) -> bool {
      message_box(title, body, MB_YESNO | MB_ICONWARNING) == IDYES
   }

   fn launcher() -> Option<PathBuf> {
      launcher()
   }

   fn set_autostart(enabled: bool) -> Result<(), Error> {
      set_autostart(enabled)
   }

   fn copy(text: &str) -> Result<(), Error> {
      copy(text)
   }

   fn open(target: &str) -> Result<(), Error> {
      open(target)
   }

   fn pick_js_path() -> Option<PathBuf> {
      pick_js_path()
   }

   fn pick_font_path() -> Option<PathBuf> {
      pick_font_path()
   }

   fn cursor_pos() -> Option<(i32, i32)> {
      cursor_pos()
   }

   fn spawn_cursor_copy_hotkey() {
      spawn_cursor_copy_hotkey()
   }

   fn notify(title: &str, body: &str) {
      balloon(title, body);
   }

   fn start_tray() {
      start_tray();
   }
}
