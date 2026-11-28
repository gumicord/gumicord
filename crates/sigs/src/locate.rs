//! Locators written once per source tree on [`Index`] queries. Each runs on
//! every binary of its [`Family`], whatever the ISA.

#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod call_idle;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod channel;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod chat;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod clickable;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod commands;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod composer;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod counts;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod dismiss_stack;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod message;
pub mod menu;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod ready;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod server_tooltip;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod settings;
pub mod spotify;
pub mod staff;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod sticker;

#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod gpui;
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub mod mana_theme;

use crate::{
   Found,
   index::{
      Func,
      Index,
      Op,
      Reg,
      Step,
   },
};

/// One instruction's bytes as Discord ships them and as patched. An x86 patch
/// is one byte and an arm64 one a whole aligned instruction, so a thread at
/// `site` runs the old or the new instruction whole.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct CodePatch {
   pub site:    usize,
   pub len:     usize,
   pub shipped: [u8; 4],
   pub patched: [u8; 4],
}

impl CodePatch {
   pub(crate) fn at(ix: &Index<'_>, site: usize, patched: &[u8]) -> Found<Self> {
      let len = patched.len();
      let shipped = ix
         .image
         .read(site, len)
         .ok_or_else(|| format!("{site:#x} is unmapped"))?;
      let mut patch = Self {
         site,
         len,
         shipped: [0; 4],
         patched: [0; 4],
      };
      patch.shipped[..len].copy_from_slice(shipped);
      patch.patched[..len].copy_from_slice(patched);
      Ok(patch)
   }
}

/// Binaries built from one Rust tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
   /// `libdiscord/desktop`: Windows, Linux and macOS Desktop Phoenix.
   Desktop,
   /// `libdiscord/crates` behind the wasm host: Android and iOS.
   Mobile,
}

pub mod mobile;

const DESKTOP: &[Family] = &[Family::Desktop];
const ALL: &[Family] = &[Family::Desktop, Family::Mobile];

/// A locator, the families it reads, and what it found as text.
pub struct Locator {
   pub name:     &'static str,
   pub families: &'static [Family],
   pub run:      for<'ix> fn(&'ix Index<'ix>) -> Found<String>,
}

pub const LOCATORS: &[Locator] = &[
   Locator {
      name:     "access gate",
      families: DESKTOP,
      run:      |ix| access_gate(ix).map(|func| format!("{func:?}")),
   },
   Locator {
      name:     "media fetch",
      families: DESKTOP,
      run:      |ix| media_fetch(ix).map(|func| format!("{func:?}")),
   },
   Locator {
      name:     "spotify auto pause",
      families: DESKTOP,
      run:      |ix| spotify::auto_pause(ix).map(|patch| format!("{patch:x?}")),
   },
   Locator {
      name:     "spotify idle activity",
      families: DESKTOP,
      run:      |ix| spotify::idle_activity(ix).map(|patch| format!("{patch:x?}")),
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "gpui builders",
      families: DESKTOP,
      run:      |ix| gpui::gpui(ix).map(|found| format!("{found:x?}")),
   },
   #[cfg(any(target_arch = "x86_64", target_os = "macos"))]
   Locator {
      name:     "composer buttons",
      families: DESKTOP,
      run:      |ix| composer::composer_buttons(ix).map(|func| format!("{func:#x}")),
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "sticker send",
      families: DESKTOP,
      run:      |ix| sticker::sticker_send(ix).and_then(|func| hookable(ix, func)),
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "sticker gates",
      families: DESKTOP,
      run:      |ix| sticker::locked_gates(ix).map(|patches| format!("{patches:x?}")),
   },
   Locator {
      name:     "menu submenu",
      families: DESKTOP,
      run:      |ix| menu::submenu(ix).map(|layout| format!("{layout:x?}")),
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "pane commands",
      families: DESKTOP,
      run:      |ix| chat::pane_commands(ix).map(|found| format!("{found:x?}")),
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "clickable",
      families: DESKTOP,
      run:      |ix| clickable::clickable(ix).map(|found| format!("{found:x?}")),
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "commands",
      families: DESKTOP,
      run:      |ix| commands::commands(ix).map(|found| format!("{found:x?}")),
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "client new",
      families: DESKTOP,
      run:      |ix| commands::client_new(ix).map(|func| format!("{func:#x}")),
   },
   Locator {
      name:     "staff flag",
      families: ALL,
      run:      |ix| staff::staff(ix).map(|staff| staff.to_string()),
   },
   Locator {
      name:     "emoji check",
      families: ALL,
      run:      |ix| {
         emoji_check(ix)
            .map(|check| format!("{:#x}, intention +{:#x}", check.func, check.intention))
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "message row",
      families: DESKTOP,
      run:      |ix| message::message_row(ix).map(|row| format!("{row:x?}")),
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "message body",
      families: DESKTOP,
      run:      |ix| {
         message::message_row(ix)
            .and_then(|row| message::message_body(ix, row.func))
            .map(|body| format!("{body:x?}"))
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "settings label",
      families: DESKTOP,
      run:      |ix| {
         settings::settings_label(ix).map(|label| {
            format!(
               "{:#x} (id {:#x}, suffix {:#x})",
               label.name, label.id, label.suffix
            )
         })
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "settings visibility",
      families: DESKTOP,
      run:      |ix| {
         settings::settings_visibility(ix).map(|guards| {
            guards
               .iter()
               .map(|guard| format!("{:#x} (imm8 {:#x})", guard.cmp, guard.imm8()))
               .collect::<Vec<_>>()
               .join(", ")
         })
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "settings section",
      families: DESKTOP,
      run:      |ix| {
         settings::settings_section(ix)
            .map(|section| format!("{:#x} (page +{:#x})", section.func, section.page_offset))
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "settings sidebar rows",
      families: DESKTOP,
      run:      |ix| {
         let section = settings::settings_section(ix)?;
         let rows = settings::settings_sidebar_rows(ix, section.page_offset)?;
         Ok(format!(
            "{rows:x?}, hooks {}, {}, {}",
            hookable(ix, rows.sidebar)?,
            hookable(ix, rows.selected).or_else(|err| {
               match (rows.selected_via, ix.isa) {
                  (Some(slot), _) => Ok(format!("through {slot:#x}")),
                  (None, crate::index::Isa::Aarch64) => {
                     Ok(format!("call {:#x} rewritten", rows.selected_call))
                  },
                  (None, _) => Err(err),
               }
            })?,
            hookable(ix, rows.push)?
         ))
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "settings title",
      families: DESKTOP,
      run:      |ix| {
         let section = settings::settings_section(ix)?;
         let title = settings::settings_title(ix, section.page_offset)?;
         Ok(format!(
            "name {:#x}, translate {:#x}, header {}, call {:#x}",
            title.name,
            title.translate,
            hookable(ix, title.header)?,
            title.call
         ))
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "settings page changed",
      families: DESKTOP,
      run:      |ix| {
         settings::settings_section(ix)
            .and_then(|section| settings::settings_page_changed(ix, section.page_offset))
            .and_then(|func| hookable(ix, func))
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "mana theme",
      families: DESKTOP,
      run:      |ix| {
         mana_theme::mana_theme(ix).and_then(|found| {
            Ok(format!(
               "set_global {}, pool {:#x}, sync {:#x}, drop {:#x}, size {:#x}, get_mut {:#x}, \
                colors {:#x}, {:x?}",
               hookable(ix, found.set_global)?,
               found.sync_pool,
               found.sync_theme,
               found.drop_in_place,
               found.size,
               found.get_mut,
               found.colors_size,
               found.layout,
            ))
         })
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "scene draw",
      families: DESKTOP,
      run:      |ix| {
         mana_theme::scene_draw(ix).and_then(|found| {
            Ok(format!(
               "draw {}, quads +{:#x}, shadows {}",
               hookable(ix, found.draw)?,
               found.quads,
               found
                  .shadows
                  .map_or_else(|| "off".to_owned(), |at| format!("+{at:#x}"))
            ))
         })
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "optimistic delete",
      families: DESKTOP,
      run:      |ix| {
         settings::optimistic_delete_of(ix).map(|found| {
            let deletes = found.deletes.iter().map(|func| format!("{func:#x}"));
            format!(
               "{} (sibling {:#x})",
               deletes.collect::<Vec<_>>().join(", "),
               found.sibling
            )
         })
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "call idle",
      families: DESKTOP,
      run:      |ix| {
         let dm = call_idle::dm_idle(ix)?;
         let afk = call_idle::guild_afk(ix)?;
         Ok(format!(
            "dm {}, afk move {}, afk disconnect {}",
            hookable(ix, dm)?,
            hookable(ix, afk.move_poll)?,
            hookable(ix, afk.disconnect_poll)?
         ))
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "pending counts",
      families: DESKTOP,
      run:      |ix| {
         let found = counts::pending_counts(ix)?;
         let badges = found
            .badges
            .iter()
            .map(|&badge| hookable(ix, badge))
            .collect::<Found<Vec<String>>>()?;
         Ok(format!(
            "badges {}, friend requests {}",
            badges.join(", "),
            hookable(ix, found.friend_requests)?
         ))
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "home count",
      families: DESKTOP,
      run:      |ix| {
         let found = counts::pending_counts(ix)?;
         hookable(ix, counts::home_count(ix, found.friend_requests)?)
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "home badge",
      families: DESKTOP,
      run:      |ix| {
         let found = counts::pending_counts(ix)?;
         hookable(ix, counts::home_badge(ix, found.friend_requests)?)
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "relationship counts",
      families: DESKTOP,
      run:      |ix| {
         counts::relationship_counts(ix)?
            .into_iter()
            .map(|tally| hookable(ix, tally))
            .collect::<Found<Vec<String>>>()
            .map(|tallies| tallies.join(", "))
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "server tooltip",
      families: DESKTOP,
      run:      |ix| {
         let found = server_tooltip::tooltip(ix)?;
         Ok(format!(
            "render {}, server id at self+{:#x}",
            hookable(ix, found.render)?,
            found.guild
         ))
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "channel sidebar",
      families: DESKTOP,
      run:      |ix| {
         let found = channel::channel_sidebar(ix)?;
         Ok(format!(
            "width {}, column {} (call {:#x}), publish {}, covered {}, rail {:#x}",
            hookable(ix, found.width)?,
            hookable(ix, found.column)?,
            found.column_site,
            hookable(ix, found.publish)?,
            hookable(ix, found.covered)?,
            found.rail
         ))
      },
   },
   #[cfg(any(target_arch = "x86_64", target_os = "macos"))]
   Locator {
      name:     "channel toolbar",
      families: DESKTOP,
      run:      |ix| {
         let found = channel::channel_toolbar(ix)?;
         Ok(format!(
            "button {}, append {}, id {:#x}, sizes {:#x}/{:#x}, click +{:#x}",
            hookable(ix, found.button)?,
            hookable(ix, found.append)?,
            found.members_id,
            found.button_size,
            found.toolbar_size,
            found.on_click
         ))
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "ready text",
      families: DESKTOP,
      run:      |ix| {
         let parse = ready_parse(ix)?;
         hookable(ix, ready::ready_text(ix, &parse)?)
      },
   },
   #[cfg(any(
      target_arch = "x86_64",
      target_os = "macos",
      all(target_os = "linux", target_arch = "aarch64")
   ))]
   Locator {
      name:     "ready session",
      families: DESKTOP,
      run:      |ix| {
         let parse = ready_parse(ix)?;
         let session = ready::ready_session(ix, &parse)?;
         Ok(format!(
            "{} (kind +{:#x} = {}, raw +{:#x})",
            hookable(ix, session.func)?,
            session.kind,
            session.raw_kind,
            session.raw
         ))
      },
   },
   #[cfg(any(target_arch = "x86_64", target_os = "macos"))]
   Locator {
      name:     "resolve font",
      families: DESKTOP,
      run:      |ix| resolve_font(ix).and_then(|func| hookable(ix, func.start)),
   },
];

/// GPUI's `TextSystem::resolve_font(&self, font: &Font) -> FontId`, the one
/// caller of the cold path that panics with `"failed to resolve font"`. Every
/// font passes through it before GPUI's caches.
pub fn resolve_font<'ix>(ix: &'ix Index<'ix>) -> Found<Func<'ix>> {
   ix.literal(b"failed to resolve font")
      .callers()
      .one("resolve_font")
}

/// The `ClientAccessGate` read the runtime makes answer "no gate". The
/// blocked page calls the `signed_in && access(..) != 2` stub, whose first
/// call is the read, and then the read itself.
pub fn access_gate<'ix>(ix: &'ix Index<'ix>) -> Found<Func<'ix>> {
   const STUB: usize = 64;

   let page = ix
      .literal(b"desktop_access_gate_blocked")
      .one("access gate page")?;
   let reads = page
      .calls()
      .windows(2)
      .filter_map(|pair| {
         let stub = ix.func(pair[0]).ok()?;
         (stub.size() <= STUB && stub.calls().first() == Some(&pair[1]))
            .then(|| ix.func(pair[1]).ok())
            .flatten()
      })
      .collect::<Vec<Func<'ix>>>();

   crate::one("access gate read", &reads)
}

/// `client_access::enforced` on Linux arm64, which the access read does not
/// call there.
///
/// `push_access` asks it and drops every message alert while it is true. In
/// a frame it runs `ldr r, [x0]; bl state; ldrb f, [x0, #flag];
/// mov o, #1; bic w0, o, f; ret`, with `add x0, r, #state; b read` outlined
/// into `state` (reached through a veneer).
pub fn elf_access_enforced<'ix>(ix: &'ix Index<'ix>) -> Found<Func<'ix>> {
   const OPEN: usize = 3;
   const MOST: usize = 0x40;
   let this = ix.isa.arg(0).ok_or("no first argument register")?;
   // `ldr r, [x0]` in the frame's first instructions keeps the scan short.
   let loads_this =
      |step: &Step| matches!(step.op, Op::Load { base, offset: 0, size: 8, .. } if base == this);
   ix.heads(OPEN, |head| head.iter().any(loads_this))
      .filter(|func| func.size() <= MOST && enforced_shape(ix, &func.steps(), this))
      .one("client_access::enforced")
}

/// Whether `steps` answer the inverse of a flag of the state `this` leads to.
fn enforced_shape(ix: &Index<'_>, steps: &[Step], this: Reg) -> bool {
   // The frame's `ldp` and the `ret` follow the `bic`.
   steps.windows(7).any(|window| {
      let [load, call, flag, one, bic, ret @ ..] = window else {
         return false;
      };
      let (
         Op::Load {
            reg: state,
            base,
            offset: 0,
            size: 8,
         },
         Op::Call(stub),
         Op::Load {
            reg: flag,
            base: from,
            size: 1,
            ..
         },
         Op::Imm { reg: one, value: 1 },
      ) = (load.op, call.op, flag.op, one.op)
      else {
         return false;
      };
      // `bic w0, w(one), w(flag)`, which has no `Op` of its own.
      let bic_not = 0x0A20_0000 | u32::from(flag) << 16 | u32::from(one) << 5 | u32::from(this);
      base == this
         && from == this
         && ix.image.read_u32(bic.at) == Some(bic_not)
         && ret.iter().any(|step| step.op == Op::Ret)
         && matches!(
            ix.outlined(stub, 2).as_deref(),
            Some([
               Step { op: Op::Offset { reg, base, .. }, .. },
               Step { op: Op::Jump(_), .. },
            ]) if *reg == this && *base == state
         )
   })
}

/// `b target` at `site`.
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub(crate) fn arm64_b(site: usize, target: usize) -> Found<u32> {
   const B: u32 = 0x1400_0000;
   const REACH: isize = 1 << 27;
   let delta = target.wrapping_sub(site).cast_signed();
   if !(-REACH..REACH).contains(&delta) || delta % 4 != 0 {
      return Err(format!(
         "{target:#x} is out of a branch's reach from {site:#x}"
      ));
   }
   let offset = u32::try_from((delta >> 2) & 0x03FF_FFFF).map_err(|err| err.to_string())?;
   Ok(B | offset)
}

/// [`crate::desktop::linux_primary_display`] for Linux arm64, read through
/// the typed index.
///
/// `primary_display(&self) -> Option<Rc<dyn PlatformDisplay>>` borrows the
/// platform's `RefCell` and matches its client: `ldr f, [x0, #borrow]; mov x,
/// #i64::MAX; cmp; b.hs; ldr k, [x0, #client]; add f, f, #1; str f, [x0,
/// #borrow]; cmp k, #2; b.ne`. It returns in registers, never touching `x8`,
/// and sits in the `Platform` vtable right after `displays`.
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub fn linux_primary_display(ix: &Index<'_>) -> Found<crate::desktop::LinuxPrimaryDisplay> {
   const HEAD: usize = 16;
   let this = ix.isa.arg(0).ok_or("no first argument register")?;
   let slot = ix.isa.slot().ok_or("no return slot register")?;
   let found = ix
      .heads(HEAD, |head| borrows_and_matches(head, this, slot).is_some())
      .iter()
      .filter_map(|func| {
         let borrow = borrows_and_matches(&func.head(HEAD), this, slot)?;
         let code_at = |at: usize| {
            ix.image
               .read_usize(at)
               .filter(|&func| ix.image.is_code(func))
         };
         let slots = ix
            .image
            .pointers_to(func.start)
            .into_iter()
            .filter(|&at| at >= 8 && code_at(at - 8).is_some() && code_at(at + 8).is_some())
            .collect::<Vec<_>>();
         let [at] = slots[..] else {
            return None;
         };
         // `displays` borrows the same `RefCell`, and returns its `Vec` through
         // the slot: empty, it is `{cap: 0, ptr: 8, len: 0}` there.
         let displays = code_at(at - 8)?;
         let displays_fn = ix.func(displays).ok()?;
         let returns_vec = returns_empty_vec(&displays_fn.steps(), slot);
         let same_cell =
            borrow_checks(&displays_fn.head(HEAD), this).any(|(_, _, offset)| offset == borrow);
         (returns_vec && same_cell).then_some(crate::desktop::LinuxPrimaryDisplay {
            primary_display: func.start,
            displays,
         })
      })
      .collect::<Vec<_>>();
   crate::one("Linux primary_display", &found)
}

/// Whether `steps` store an empty `Vec` of 8-aligned items through `slot`:
/// `mov w, #8; str xzr, [slot, #16]; stp xzr, w, [slot]`, in any order.
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
fn returns_empty_vec(steps: &[Step], slot: Reg) -> bool {
   const ZERO: Reg = 31;
   steps.windows(3).any(|window| {
      window.iter().any(|step| {
         let Op::StorePair {
            values: [ZERO, ptr],
            base,
            offset: 0,
            size: 8,
         } = step.op
         else {
            return false;
         };
         base == slot && window.iter().any(|set| matches!(set.op, Op::Imm { reg, value: 8 } if reg == ptr))
      }) && window.iter().any(|step| {
         matches!(step.op, Op::Store { value: crate::index::Value::Reg(ZERO), base, offset: 16, size: 8 } if base == slot)
      })
   })
}

/// The `RefCell` borrow flags `head` checks at `this`: `(step, flag register,
/// offset)` for each `ldr flag, [this, #offset]` compared with `i64::MAX`.
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
fn borrow_checks(head: &[Step], this: Reg) -> impl Iterator<Item = (usize, Reg, isize)> + '_ {
   head.iter().enumerate().filter_map(move |(at, step)| {
      let Op::Load {
         reg: flag,
         base,
         offset,
         size: 8,
      } = step.op
      else {
         return None;
      };
      let checked = head[at + 1..]
         .iter()
         .take(2)
         .any(|next| matches!(next.op, Op::Imm { value, .. } if value == i64::MAX.cast_unsigned()));
      (base == this && checked).then_some((at, flag, offset))
   })
}

/// The borrow flag's offset when `head` borrows a `RefCell` at `this` and
/// compares the word after the flag with 2, without reading a return slot.
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
fn borrows_and_matches(head: &[Step], this: Reg, slot: Reg) -> Option<isize> {
   if head
      .iter()
      .any(|step| matches!(step.op, Op::Move { src, .. } if src == slot))
   {
      return None;
   }
   borrow_checks(head, this).find_map(|(at, flag, borrow)| {
      let rest = &head[at + 1..];
      let client_at = borrow.checked_add(8)?;
      let increments = rest.iter().any(|next| {
         matches!(next.op, Op::Offset { base, offset: 1, .. } if base == flag)
      });
      let stores = rest.iter().any(|next| {
         matches!(next.op, Op::Store { base, offset, size: 8, .. } if base == this && offset == borrow)
      });
      let client = rest.iter().enumerate().find_map(|(i, next)| {
         match next.op {
            Op::Load {
               reg,
               base,
               offset,
               size: 8,
            } if base == this && offset == client_at => Some((i, reg)),
            _ => None,
         }
      });
      let compares = client.is_some_and(|(i, kind)| {
         rest[i + 1..]
            .iter()
            .any(|next| matches!(next.op, Op::Cmp { reg, value: 2 } if reg == kind))
      });
      (increments && stores && compares).then_some(borrow)
   })
}

/// [`crate::desktop::wayland_frame`] for Linux arm64, read through the typed
/// index.
///
/// Both functions take the 5-word `WaylandWindow` (`state`, `callbacks`,
/// `status`, `ping`, `requested`). `frame` opens `ldr s, [x0, #0x10]; mov m,
/// #1; strb m, [s, #0x10]` and loads the state and callbacks from the first
/// two words, then reads `force_render` with its first byte load off the
/// state. `request_frame` moves `status` from idle 7 to requested 5 and tail
/// calls `Ping::ping(&self.ping)`.
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub fn wayland_frame(ix: &Index<'_>) -> Found<crate::desktop::WaylandFrame> {
   const HEAD: usize = 16;
   const STATUS: isize = 0x10;
   const REQUEST_MOST: usize = 0x80;
   let this = ix.isa.arg(0).ok_or("no first argument register")?;
   let loads = |head: &[Step], offset: isize| {
      head.iter().find_map(|step| {
         match step.op {
            Op::Load {
               reg,
               base,
               offset: at,
               size: 8,
            } if base == this && at == offset => Some(reg),
            _ => None,
         }
      })
   };
   let marks_in_flight = |head: &[Step]| {
      loads(head, STATUS).is_some_and(|status| {
         head.iter().any(|step| {
            matches!(step.op, Op::Store { value: crate::index::Value::Reg(value), base, offset: STATUS, size: 1 }
               if base == status
                  && head.iter().any(|set| matches!(set.op, Op::Imm { reg, value: 1 } if reg == value)))
         })
      })
   };
   let frame = ix
      .heads(HEAD, |head| {
         marks_in_flight(head) && loads(head, 0).is_some() && loads(head, 8).is_some()
      })
      .one("Wayland frame")?;
   let head = frame.head(HEAD * 2);
   let state = loads(&head, 0).ok_or("Wayland frame loads no state")?;
   let force_render =
      force_render(ix, &head, this, state).ok_or("Wayland frame force_render did not decode")?;
   let requests = ix
      .heads(4, |head| {
         loads(head, STATUS).is_some_and(|status| {
            head.iter().any(|step| {
               matches!(step.op, Op::Load { base, offset: STATUS, size: 1, .. } if base == status)
            }) && head.iter().any(|step| matches!(step.op, Op::Cmp { value: 7, .. }))
         })
      })
      .filter(|func| func.size() <= REQUEST_MOST)
      .iter()
      .filter_map(|func| {
         let steps = func.steps();
         let requested = steps
            .iter()
            .any(|step| matches!(step.op, Op::Imm { value: 5, .. }));
         let (last, body) = steps.split_last()?;
         let Op::Jump(ping) = last.op else {
            return None;
         };
         (requested && passes_ping(ix, body, this) && ix.image.is_code(ping)).then_some(ping)
      })
      .collect::<Vec<_>>();
   let ping = crate::one("Wayland request_frame", &requests)?;
   Ok(crate::desktop::WaylandFrame {
      frame: frame.start,
      force_render,
      ping,
   })
}

/// `force_render`'s offset in the window state: `frame`'s first byte load off
/// it. The state's fields sit past 4 KiB, reached through `add r, state, #n`,
/// so each register's offset from the state is followed in instruction order.
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
fn force_render(ix: &Index<'_>, head: &[Step], this: Reg, state: Reg) -> Option<usize> {
   let caller_saved = ix.isa.caller_saved();
   let mut from_state = [None::<isize>; 32];
   for step in head {
      match step.op {
         Op::Load {
            reg,
            base,
            offset: 0,
            size: 8,
         } if reg == state && base == this => from_state[usize::from(reg)] = Some(0),
         Op::Load {
            base,
            offset,
            size: 1,
            ..
         } if from_state[usize::from(base)].is_some() => {
            return from_state[usize::from(base)]
               .and_then(|from| from.checked_add(offset))
               .and_then(|at| usize::try_from(at).ok());
         },
         Op::Offset { reg, base, offset } => {
            from_state[usize::from(reg)] =
               from_state[usize::from(base)].and_then(|from| from.checked_add(offset));
         },
         Op::Move { dst, src } => from_state[usize::from(dst)] = from_state[usize::from(src)],
         op => {
            let clobbered = if matches!(op, Op::Call(_)) {
               caller_saved | step.writes
            } else {
               step.writes
            };
            for (reg, held) in from_state.iter_mut().enumerate() {
               if clobbered & (1 << reg) != 0 {
                  *held = None;
               }
            }
         },
      }
   }
   None
}

/// Whether `body` leaves `&self.ping` (`self + 0x18`) in the first argument:
/// the last write to it is that offset off a copy of the receiver, calls
/// clobbering the caller-saved registers.
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
fn passes_ping(ix: &Index<'_>, body: &[Step], this: Reg) -> bool {
   const PING: isize = 0x18;
   let caller_saved = ix.isa.caller_saved();
   let mut receiver = 1u32 << this;
   let mut passes = false;
   for step in body {
      match step.op {
         Op::Offset {
            reg,
            base,
            offset: PING,
         } if reg == this && receiver & (1 << base) != 0 => {
            receiver &= !(1 << reg);
            passes = true;
         },
         Op::Move { dst, src } => {
            if receiver & (1 << src) != 0 {
               receiver |= 1 << dst;
            } else {
               receiver &= !(1 << dst);
            }
            passes &= dst != this;
         },
         op => {
            let clobbered = if matches!(op, Op::Call(_)) {
               caller_saved | step.writes
            } else {
               step.writes
            };
            receiver &= !clobbered;
            passes &= clobbered & (1 << this) == 0;
         },
      }
   }
   passes
}

/// `libdiscord_media::fetch`, the function that enters its tracing span.
pub fn media_fetch<'ix>(ix: &'ix Index<'ix>) -> Found<Func<'ix>> {
   ix.tracing("libdiscord_media::fetch")
      .one("libdiscord_media::fetch")
}

/// `getEmojiUnavailableReason(&Emoji, &EmojiContext)`, a leaf that answers 3
/// for profiles before anything else.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct EmojiCheck {
   pub func:      usize,
   /// `EmojiContext.intention`, 3 (`CHAT`) for the message box.
   pub intention: usize,
}

/// Every build opens it `intention = ctx.intention; if intention | 2 == 14
/// { return 3 }`, a byte load off the second argument, a compare with 14, a
/// branch and a return of 3 within 8 instructions.
pub fn emoji_check(ix: &Index<'_>) -> Found<EmojiCheck> {
   const HEAD: usize = 8;
   let context = ix.isa.arg(1).ok_or("no second argument register")?;
   let opens = |step: &Step| matches!(step.op, Op::Load { base, size: 1, .. } if base == context);
   // Rejecting on the first instruction keeps the scan of every function to one decode each.
   let checks = ix
      .heads(1, |head| head.first().is_some_and(opens))
      .filter(|func| {
         let head = func.head(HEAD);
         let ops = head.iter().skip(1).map(|step| step.op);
         ops.clone().any(|op| matches!(op, Op::Cmp { value: 14, .. }))
            && ops.clone().any(|op| matches!(op, Op::Imm { value: 3, .. }))
            && ops.clone().any(|op| op == Op::Ret)
            && ops.clone().any(|op| matches!(op, Op::Branch(_)))
      });
   let func = checks.one("emoji check")?;
   let Some(Op::Load { offset, .. }) = func.steps().first().map(|step| step.op) else {
      return Err(format!("emoji check at {func:?} reads no context byte"));
   };
   Ok(EmojiCheck {
      func:      func.start,
      intention: usize::try_from(offset)
         .map_err(|_| format!("emoji check at {func:?} reads a negative offset"))?,
   })
}

/// [`ready::ready_parse`] from the registry's READY handler.
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
fn ready_parse<'ix>(ix: &'ix Index<'ix>) -> Found<Func<'ix>> {
   let registry = ix.registry()?;
   let id = registry.id("READY").ok_or("the registry has no READY")?;
   ready::ready_parse(ix, registry.entry(id).handler)
}

/// `func` with the whole instructions an x86-64 entry hook displaces there.
/// arm64 hooks always displace four.
#[cfg(any(
   target_arch = "x86_64",
   target_os = "macos",
   all(target_os = "linux", target_arch = "aarch64")
))]
pub fn hookable(ix: &Index<'_>, func: usize) -> Found<String> {
   match ix.isa {
      crate::index::Isa::X86_64 { .. } => {
         crate::desktop::entry_moved(ix.image, func)
            .map(|moved| format!("{func:#x} ({moved} bytes moved)"))
      },
      _ => entry_hookable(ix, func).map(|()| format!("{func:#x}")),
   }
}

/// Whether sunhook can hook `func`'s entry. On arm64 it jumps back from the
/// moved opening through `x17`, or `x16` when the opening sets `x17`, so an
/// opening that sets both has no register left for the jump.
pub fn entry_hookable(ix: &Index<'_>, func: usize) -> Found<()> {
   /// The instructions an arm64 entry hook displaces.
   const DISPLACED: usize = 4;
   /// sunhook's jump when no island is in reach, as on macOS.
   const JUMP: usize = 20;
   /// `x16` and `x17`.
   const SCRATCH: u32 = 3 << 16;
   if ix.isa != crate::index::Isa::Aarch64 {
      return Ok(());
   }
   let opened = ix.func(func)?;
   if opened.end - opened.start < JUMP {
      return Err(format!(
         "{func:#x} is {} bytes, shorter than sunhook's {JUMP}-byte jump",
         opened.end - opened.start
      ));
   }
   let sets = opened
      .head(DISPLACED)
      .iter()
      .fold(0, |seen, step| seen | step.writes & SCRATCH);
   if sets == SCRATCH {
      return Err(format!(
         "{func:#x} sets x16 and x17 as it opens, leaving sunhook no register to jump back through"
      ));
   }
   Ok(())
}
