---
phase: 51-link
reviewed: 2026-12-17T00:00:00Z
depth: standard
files_reviewed: 73
findings:
  critical: 5
  warning: 17
  info: 12
  total: 34
status: issues_found
---

# Phase 51: Code Review (сводный)

Ревью выполнено двумя проходами: Rust-часть (`crates/`, `migrations/`) и клиентская часть
(`link-ui/`, `packages/`, `ui/`). Идентификаторы находок имеют префикс прохода:
`R-` для Rust, `U-` для UI (например, `R-CR-01`, `U-WR-03`).

# Часть 1 — Rust

# Phase 51: Code Review Report (Rust / migrations)

**Reviewed:** 2026-12-17
**Depth:** standard (phase-51 diff from `50b53b6b^`)
**Files Reviewed:** 24
**Status:** issues_found

## Summary

I reviewed the Rust side of phase 51: the Link client (API proxy, the `trackly-att` scheme, the notify window, tray, overlay, sound, system toasts, the WS clock-jump watchdog) and the server-side IM accounting (mentions, unread reactions, mute, prefs, migrations V068/V069). Cargo was not run.

**Windows-only code (`#[cfg(windows)]`) that macOS never compiles.** I checked it against the sources in `~/.cargo/registry`:
- `PlaySoundW` in windows 0.62.2 takes `(P0: Param<PCWSTR>, Option<HMODULE>, SND_FLAGS) -> BOOL`.
- `SND_FLAGS` has `BitOr`.
- The `Win32_Media_Audio` feature pulls in `Win32_Foundation`.
- `ToastNotificationManager::CreateToastNotifierWithId(&HSTRING)` and `ToastNotifier::Setting()` both exist under `UI_Notifications`.
- `NotificationSetting::Enabled` exists.
- In tauri-winrt-notification 0.8.1:
  - `Toast::POWERSHELL_APP_ID` is an associated const.
  - `on_activated` takes `Fn(Option<String>) -> Result<()> + Send + 'static`.
  - `Duration::Short` exists, and `sound(None)` is valid.
- In tauri 2.12.7, `WebviewWindow::set_overlay_icon(Option<Image>)` is `cfg(target_os = "windows")`, and the only call is inside `#[cfg(windows)]`.

I found no type, import or signature errors in this code. The compile risk is low.

Server-side accounting is mostly consistent:
- Mention rows are written in the same writer transaction as send and edit.
- Deleting a message clears its mention and unread-reaction rows.
- All new endpoints check `require_active_caller_on`.
- Every `map_member` SELECT was extended with `muted`.
- Both migrations end with `PRAGMA user_version`.

The main defect is in the new notify window lifecycle. The other findings are about defense in depth for the second window and the `trackly-att` origin, plus a few accounting edge cases.

## Critical Issues

### R-CR-01: First notification after start is lost, and an invisible always-on-top window is left in the middle of the screen

**File:** `crates/link-app/src/notify.rs:117-165`
**Issue:**
1. `apply_state` creates the notify window lazily (`ensure_window`), then immediately calls `app.emit_to(LABEL, "link-notify-state", payload)` and `win.show()`.
2. At that moment `notify.html` has not loaded yet. The listener is only registered in `NotifyApp.svelte`'s `onMount` (`listen('link-notify-state', …)`), so the event is dropped. Tauri does not queue events for listeners that do not exist yet.
3. Nothing in `crates/link-app/src` pre-warms the window: `ensure_window` is only called from `apply_state`. So this happens on the first popup of every session.
4. The window is shown at its builder defaults: 392x100 logical, at the default position, transparent, `always_on_top`. `reposition` is only reached through `link_notify_resize`.
5. `NotifyApp` only calls `notifyResize` when the content height is `> 0`. With no state, nothing is rendered, so the size never changes.
6. Result: the first "own" notification never appears. A transparent, top-most window sits over other apps, and on Windows it still hit-tests and swallows clicks in that rectangle. This lasts until the next state update.

**Fix:** Make the window pull its state, or have Rust buffer it until the page reports ready. Position the window before showing it.
```rust
// notify.rs
static LAST: Mutex<Option<(Value, u32)>> = Mutex::new(None);
pub fn apply_state(app: &AppHandle, payload: Value, count: u32) {
    *LAST.lock().unwrap_or_else(|p| p.into_inner()) = Some((payload.clone(), count));
    if !should_show(count) { return hide(app); }
    let fresh = app.get_webview_window(LABEL).is_none();
    let Some(win) = ensure_window(app) else { return };
    if fresh { return; } // the page will call link_notify_ready -> replay LAST + show
    reposition(app, &win, /* last known height or minimum */ 100.0);
    let _ = app.emit_to(LABEL, "link-notify-state", payload);
    show_without_focus(&win);
}
// new command link_notify_ready (notify window only): replay LAST, reposition, show.
```
Alternatively, pre-create the hidden window at startup and keep the "ready" handshake.

## Warnings

### R-WR-01: The new `notify` window can call every app command; only some check the window label

**File:** `crates/link-app/build.rs:1-3`, `crates/link-app/capabilities/notify.json`, `crates/link-app/src/commands.rs:233-382`
**Issue:**
- `tauri_build::build()` is called without an `AppManifest` that lists the commands. Because of that, the capability files cannot restrict app commands, and every `#[tauri::command]` can be invoked from any window, including the new `notify` window. That window renders other users' message text.
- Phase 51 guards `link_api`, `link_upload`, `link_set_unread`, `link_set_look`, `link_play_sound` and `link_system_notify` with `is_main_window`.
- These commands have no guard:
  - existing: `link_logout`, `link_reset_enrollment`, `link_quit`, `link_reveal_path(path)`, `link_login`, `link_submit_invite`;
  - new: `link_notify_state`.
- Before this phase only `main` existed, so this is new exposure. CSP `script-src 'self'` lowers the risk but does not remove it. Any XSS or render bug in the notify window could log the user out, reset enrollment, or reveal arbitrary paths.

**Fix:** Two parts:
1. Declare the app commands in `tauri_build::Builder::new().app_manifest(AppManifest::new().commands(&COMMAND_NAMES))`. Then grant `notify.json` only `allow-link-notify-resize`, `allow-link-notify-action` and `allow-link-notify-hide`, and give `main.json` the rest.
2. Add a label check to `link_notify_state` (main only) and to `link_notify_resize`/`link_notify_hide` (notify only).

### R-WR-02: The `trackly-att` responses run under a Tauri "local" origin but have no sandbox CSP and send `ACAO: *`

**File:** `crates/link-app/src/att_protocol.rs:114-153`
**Issue:**
- In tauri 2.12.7, `is_local_url` treats any registered custom protocol as local (`webview/mod.rs:1978-1995`). A document served from `trackly-att` / `http://trackly-att.localhost` is therefore on the IPC-local side, and `frame-src` in `tauri.conf.json` allows it in an iframe of `main`.
- `build_response` forwards the server's `Content-Type` and inline flag as-is (`safe_mime` only filters characters).
- It adds `Access-Control-Allow-Origin: *` but no `Content-Security-Policy`.
- The server currently refuses HTML/SVG at upload (`attachment_media::sniff`), so this is not exploitable today. However, the only safeguard is a server-side check in another crate, and attachments uploaded before that sniff existed are not covered.

**Fix:**
- Add `Content-Security-Policy: sandbox; default-src 'none'; img-src 'self'; media-src 'self'; style-src 'unsafe-inline'` to file responses.
- Force `application/octet-stream` unless the MIME type is in the same inline allowlist the server uses (jpeg/png/webp/gif/pdf, plus whatever media types the viewer needs).
- Drop `Access-Control-Allow-Origin: *`. The app origin is the only consumer, so echo that origin or omit the header.

### R-WR-03: `link_notify_resize` height is not bounded

**File:** `crates/link-app/src/notify.rs:138-148`, `crates/link-app/src/commands.rs:361-364`
**Issue:**
- `h_logical` comes straight from the webview. `h_logical.max(1.0) * scale` is cast `as u32`, which saturates at `u32::MAX` for huge values.
- The y position becomes `bottom - h`, which is far off-screen negative.
- A bad `ResizeObserver` value or a hostile call can create a giant top-most, unfocusable, transparent window that covers the whole desktop.

**Fix:** Clamp to the work area: `let h = h_logical.clamp(1.0, work.height as f64 / scale);` before calling `place` and `set_size`, and reject non-finite input.

### R-WR-04: A mention added by editing an already-read message never reaches `unread_mention_count`

**File:** `crates/trackly-infra/src/repos/im_sqlite.rs:569-588`, `crates/trackly-app/src/services/im_service.rs:1102-1112`
**Issue:**
- D-05/D-06 make "an edit with a new @mention of me" a reason to notify that also breaks through mute.
- The edit path writes the mention with `rev = outcome.row.rev`, which the per-page `attention` uses correctly.
- But `unread_mention_count_on` filters on `m.seq > last_read_seq`, so such a mention is never counted.
- In a muted conversation the only trace is the transient live notification. The tray dot (D-04) and the post-reconnect summary (D-17) both rely on the server counters and miss it.

**Fix:** Either count mentions by revision against a per-member "mention seen" cursor (`x.rev > member.mention_seen_rev`), or add a separate unread-mention marker that `im_mark_read` clears. If the current behaviour is intended, record it as a decision in CONTEXT.

### R-WR-05: The WS clock-jump watchdog depends on platform clock behaviour and rebuilds its baseline on every frame

**File:** `crates/link-app/src/ws_client.rs:124-143`
**Issue:**
- A new `interval_at` and a new `last_wall`/`last_mono` baseline are created on every `next_frame` call. On a chatty socket, where frames arrive more often than every 5 s, the check never runs.
- On Windows (the primary platform), `std::time::Instant` is QPC-based and, unlike `mach_absolute_time` on macOS, keeps counting during sleep. After waking, `wall ≈ mono`, so `clock_gap` never fires, and detection falls back to the idle deadline plus the probe.
- The opposite failure also exists: an NTP step of more than 30 s while running (domain PCs after a large time correction) produces a spurious `Dead` and a reconnect.
- The code works as a macOS-only aid. Its comments and tests claim LNK-09 coverage it does not provide on Windows.

**Fix:**
- Keep the baseline in `WsConn` so it survives across `next_frame` calls.
- On Windows, detect resume through `WM_POWERBROADCAST`/`PBT_APMRESUMEAUTOMATIC`, or compare against `QueryUnbiasedInterruptTime`, which excludes sleep.
- Document that a step change in wall time also triggers a reconnect.

## Info

### R-IN-01: `percent_decode` accepts a sign character in the hex escape

**File:** `crates/link-app/src/commands.rs:327-343`
**Issue:** `u8::from_str_radix("+1", 16)` returns `Ok(1)`, so `%+1` decodes to byte 0x01. This is harmless because the server sanitizes names, but it is not strict.
**Fix:** Check `hex.bytes().all(|b| b.is_ascii_hexdigit())` before parsing.

### R-IN-02: `link_upload` has no client-side size cap and clones the whole body

**File:** `crates/link-app/src/commands.rs:322`
**Issue:** `bytes.clone()` doubles peak memory for large files, and there is no early rejection above the server limit.
**Fix:** Take ownership of the body instead of cloning, and reject above a configured maximum before the network call.

### R-IN-03: `att_protocol` buffers the whole response, capped at 100 MB

**File:** `crates/link-app/src/att_protocol.rs:18,179-194`
**Issue:** A video player's `Range: bytes=0-` against a file over 100 MB returns the remaining bytes, so the fetch fails with `Decode` and the response is a 500. Large videos cannot play.
**Fix:** Clamp open-ended ranges to a chunk size (for example `bytes=N-(N+8MB)`) before forwarding.

### R-IN-04: The overlay uses a hard-coded `"main"` label

**File:** `crates/link-app/src/tray.rs:371,388`
**Issue:** `apply_overlay` and `apply_look` use the literal `"main"`, while the rest of the crate uses `crate::runtime::MAIN_WINDOW`.
**Fix:** Use `MAIN_WINDOW`.

### R-IN-05: `apply_look` resets the window icon on every unread-count change

**File:** `crates/link-app/src/tray.rs:386-395`
**Issue:** `set_look` treats a change in `unread` as a full look change, so `window.set_icon` runs with an identical bitmap each time. On Windows this refreshes the taskbar button icon, which works against D-24's "no flashing" goal.
**Fix:** Call `set_icon` only when `direction` or `icon` changed.

### R-IN-06: `reactions_seen` and `mute` accept members who have left the conversation

**File:** `crates/trackly-app/src/services/im_service.rs:1360-1366,2245-2250`; `crates/trackly-infra/src/repos/im_ops.rs:956-975`
**Issue:**
- `member_row_on(...).ok_or(NotFound)` and `mute_set_on` do not check `left_at_utc`.
- A member who left can toggle `muted` and receives `scope=mute`/`scope=reaction` signals.
- This is inconsistent with `reactions_unread_list_on`, which filters `left_at_utc IS NULL`.

**Fix:** Require `left_at_utc IS NULL` in both paths, or document that this is allowed.

---

_Reviewed: 2026-12-17_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

# Часть 2 — UI

# Phase 51: Code Review Report (UI / клиентская часть)

**Reviewed:** 2026-12-16T22:02:52Z
**Depth:** standard (diff `50b53b6b^..HEAD`, plus the Rust/server code these files call, read where the behaviour depends on it)
**Files Reviewed:** 49
**Status:** issues_found

## Summary

The pure policies (`notifyPolicy`, `notifyBadge`, `notifyCards`, `notifyLife`, `notifyBrowser`) are
clean and match the decisions. The bugs are in the stateful layer that wires them together:
- The notifier drops messages in a conversation it sees for the first time.
- The notifier does not check the read cursor when it raises a card or a catch-up summary.
- The first event sent to the lazily created notification window is lost.
- Optimistic writes in `linkPrefs` conflict with the `scope=prefs` signal that the server sends
  back to the writer, so a queued write can be skipped silently.

There is no XSS path. All notification text is rendered by interpolation, the `{@html}`/`innerHTML`
grep is empty, and the emoji `src` comes only from the built-in set. No effect writes state it
also reads: the notifier effect calls `onListChanged` under `untrack`. Listeners and timers are
removed on destroy everywhere I checked.

## Critical Issues

### U-CR-01: A new conversation drops every message except «вас добавили», so the first personal message from a new contact never notifies

**File:** `packages/chat/src/stores/notifier.svelte.ts:325-345` (plus `onListChanged` 603-616 and `catchUp` 553-557)
**Issue:** A conversation missing from `cursors` gets the cursor `{rev:0, lastSeq:0, fresh:true}`.
`handleEntry` for `fresh` raises a card only when `m.attention === 'added'`. It then moves the
cursor to the maximum `rev`/`seq`, so nothing else from that batch is ever notified.

The server sets `added` only on the system line «вас добавили в комнату»
(`im_sqlite.rs::attention_for_page_on`, through `im_added_notice`). A dialog never has that
line. So:
- the first message from a colleague who has never written before (a new dialog) gives no
  toast, no window, no system notification and no sound;
- in a room where you were just added, messages posted in the same `im_sync` window (including
  @mentions of you) are also dropped.

Only the row badge shows anything.
**Fix:** In the `fresh` branch, treat messages after the point you joined as new. Simplest
version: raise every message that is not your own, not deleted and has `seq > conv.lastReadSeq`,
the same way as the regular branch.
```ts
if (cur.fresh) {
  const readTo = known.lastReadSeq ?? 0;
  for (const m of [...msgs].sort((x, y) => x.seq - y.seq)) {
    maxRev = Math.max(maxRev, m.rev); maxSeq = Math.max(maxSeq, m.seq);
    if (m.deleted || m.isOwn || (me !== null && m.authorUserId === me)) continue;
    if (m.seq <= readTo && m.attention !== 'added') continue;
    const event: NotifyEvent = m.attention === 'added' ? 'added' : 'message';
    raise({ event, attention: m.attention ?? null, conv: known, convId: conv.id,
            item: messageItem(event, known, m), seq: m.seq, id: m.id, reaction: false });
  }
  ...
}
```
Add a gate case: new dialog plus first message gives a card and a sound.

### U-CR-02: Optimistic settings write races with its own `scope=prefs` signal, so a queued write is skipped silently

**File:** `link-ui/src/lib/linkPrefs.ts:35-43, 63-78` (with `App.svelte` `bindSignals`)
**Issue:** `prefs_set` on the server publishes `StateChanged{scope:"prefs"}` to **all**
sessions of the user, the writer included (`im_service.rs:2219-2227`). `bindSignals`
then calls `refresh()`, which does `++epoch`. Every `set()` already in the queue then hits one of
these:
- the job has not started yet: `if (my !== epoch) return;` skips it, and the change never reaches
  the server;
- the job is in flight: its reply and its rollback (`apply(previous, true)`) are ignored, so a
  failure shows no `failed` alert;
- the `refresh` response arrives before a later write and overwrites the optimistic value. The
  switch jumps back.

Scenario: the user changes «Звук», «Реакции» and «Вид» in quick succession (three `set` calls).
After the first commit its signal bumps `epoch`, the third job is dropped, and `refresh` shows
the old value as if the server rejected it, with no error shown. This is silent loss of a user
setting, which goes against D-21.
**Fix:** Separate the "reset on logout" epoch from refresh sequencing. `refresh` should not
invalidate writes, and should not apply its result while writes are pending:
```ts
let resetEpoch = 0; let readSeq = 0; let pending = 0;
async function refresh() {
  const my = ++readSeq, re = resetEpoch;
  const raw = await api('link_prefs_get', {});
  if (re === resetEpoch && my === readSeq && pending === 0) apply(normalizePrefs(raw));
}
set(patch) { pending++; const re = resetEpoch; ... job.finally(() => pending--); if (re !== resetEpoch) return; ... }
```
After the queue drains, run one `refresh` to pick up the final server state.

### U-CR-03: The notification window is created lazily, and the first `link-notify-state` reaches it before it subscribes

**File:** `link-ui/src/notify/NotifyApp.svelte:53-63` (contract with `crates/link-app/src/notify.rs:156-163, 117-135`)
**Issue:** `apply_state` calls `ensure_window` (`build()` on first use), then immediately
`emit_to(LABEL, "link-notify-state", …)` and `show()`. NotifyApp subscribes with `listen` only in
`onMount`, after WebView2 starts, `notify.html` loads and the bundle runs, which takes hundreds
of ms. Tauri does not buffer events, so the first payload is lost. Results:
- the first notification after Link starts (often the only one) is not shown;
- an empty, transparent, always-on-top window appears at the default position with the default
  height of 100. `notifyResize` never fires because the content is empty.

The comment «прогрев WebView2» says the window was meant to be created in advance, but nothing
calls `ensure_window` at startup.
**Fix:** Add a handshake. NotifyApp sends `link_notify_ready` after `listen`, and Rust stores the
last payload and re-sends it on `ready`. Alternatively, create the window hidden at startup and
pull the state with a command (`link_notify_get_state`) in `onMount`. Either way, Rust should
not `show()` the window until it has received `ready`.

### U-CR-04: Cards and the catch-up summary ignore the read cursor, so messages already read on another device show up after sleep (D-12/D-17/D-18)

**File:** `packages/chat/src/stores/notifier.svelte.ts:349-369, 271-274, 509-541, 627-641`
**Issue:** `handleEntry` raises any message with `seq > cursor.lastSeq` and never compares it with
`conv.lastReadSeq`. After sleep, `catchUp` first runs `loadConversations()` (this is where the
list changes and `sweep` runs on an empty stack), and only then requests `im_sync` and raises
cards. After that the list does not change, so `sweep` does not run again. Two consequences:
- If the user read everything in the RDS session while the work PC was asleep (D-18), then on
  wake the PC shows a summary «N новых сообщений» and **sticky** cards for each @mention/reply.
  These are `HOLD_KINDS`, so they stay until closed manually, even though everything is read.
- The summary has `seq = +Infinity` in `meta` (line 533), so `sweep` never removes it. UI-SPEC
  §4.3 says «Сводка пересчитывает числа; при нуле — снимается», and that is not implemented.

**Fix:** In `handleEntry`, skip messages with `m.seq <= (known.lastReadSeq ?? 0)`, both for
`raise` and for `catchEvents`. Call `sweep()` at the end of `catchUp` and `syncOne`. Store a
`perConv: Map<convId, maxSeq>` for the summary. In `sweep`, recalculate `messages`/`conversations`
from the current `lastReadSeq` and remove the summary when the count reaches 0.

## Warnings

### U-WR-01: `catchUp` has no reentrancy guard; overlapping resyncs break the summary and cause a burst

**File:** `packages/chat/src/stores/notifier.svelte.ts:543-585, 660-662`
**Issue:** Two `trackly-resync` events close together (WS reconnect plus wake) start two
`catchUp` runs. The first run's `finally` sets `catchingUp = false` and clears `catchEvents` while
the second is still waiting for `im_sync`. The second run's messages then go through the normal
path: one card and one sound per message instead of a summary. Its summary events are also lost
to the shared `catchEvents = []`.
**Fix:** Use a single in-flight promise with a "run again" flag (`if (catching) { again = true; return; }`), and keep `catchingUp`/`catchEvents` tied to that one run.

### U-WR-02: `loadReactions` has no response sequencing; a stale snapshot removes a card and the next frame notifies again

**File:** `packages/chat/src/stores/notifier.svelte.ts:448-507`
**Issue:** `baseline()`/`catchUp` start `loadReactions(null, true)`, and reaction frames start
`loadReactions(conv, false)` at the same time. If the older full snapshot arrives after the newer
per-conversation one, the loop at 498-503 removes key K (it is not in the stale `seen`) and
removes the card. The next `scope=reaction` frame sees K as new and raises a **second**
notification for the same reaction.
**Fix:** Use a monotonic `reactionsReq` counter. Apply the deletion branch only if no newer
request for the same scope (or `null`) has started.

### U-WR-03: A reaction on a message that is already on screen is never marked as seen (D-08)

**File:** `packages/chat/src/stores/reactionSeen.svelte.ts:37-49, 119-131`; `packages/chat/src/stores/readTracker.svelte.ts:139-152`
**Issue:**
1. `readTracker.evaluate` removes a confirmed `seq` from `candidates`, and IntersectionObserver
   does not fire again for an element that stays visible. A reaction that arrives on a message
   already visible (and confirmed earlier) never reaches `noteConfirmed`. The heart badge and
   the counter stay until the conversation is reopened or the message is scrolled away and back.
   The "К непрочитанной реакции" button also hides itself, because `nextTarget` filters out
   visible `seq`.
2. When a conversation opens, `startTracking` and `loadForConversation` run in parallel. If
   confirmation arrives before `fetchItems` completes, `noteConfirmed` returns early
   (`items.length === 0`) and the `seq` is not re-offered.
3. `reset()` (leaving the conversation, `closeSelected`) clears `queued` and the timer **without
   flush**, so seen ids from the last 500 ms are lost. `readTracker` does flush in this case
   (`reset(true)`).

**Fix:** In `fetchItems`, after updating `items`, compare against `chatRead.maxVisibleSeq` and the
current `visibleSeqs` (or ask the tracker for "confirmed seqs") and queue the ones already seen.
In `reset`, call `void flush()` before clearing when the conversation is being left.

### U-WR-04: The mute rollback overwrites newer state

**File:** `packages/chat/src/stores/conversations.svelte.ts:140-162`
**Issue:** `prev` is captured before the request. With mute then unmute in quick succession, a
failed first request rolls back to `prev` (false) after the second has already set `true` and
succeeded. A list refresh (`scope=mute`) can also land between the request and the rollback, and
the stale `prev` overwrites the server value.
**Fix:** Use a per-conversation `muteReq` counter and roll back only if this is the latest
request. On error, prefer `scheduleRefresh()` over writing `prev`.

### U-WR-05: A rollback in `linkPrefs.set` restores the optimistic value of an earlier failed write

**File:** `link-ui/src/lib/linkPrefs.ts:64-74`
**Issue:** `previous = current` is captured at call time, and `current` already includes the
optimistic patch of earlier queued `set` calls. If A fails and then B fails, B rolls back to the
state that includes A's patch. The UI shows a value the server never saved. On success, A's
`reply` also temporarily reverts B's optimistic value (the switches flicker).
**Fix:** Keep `confirmed` (the last server value) separately. After each job, apply
`confirmed + patches of pending jobs`, and on error drop only this job's patch.

### U-WR-06: Link focus comes only from DOM `focus/blur/visibilitychange`; this was not verified for a window shown from the tray (WebView2)

**File:** `link-ui/src/lib/notifyBridge.svelte.ts:57, 64, 223-231`
**Issue:** `focused` drives everything: toast vs window, whether the open conversation counts as
read, `sweep`. With `show_and_focus` (tray, «Открыть» on a card), focus goes to the top-level
HWND. The DOM `focus` event and `document.hasFocus()` become true only after the WebView2
controller receives focus. Whether wry forwards that focus reliably was not checked on Windows
(UNVERIFIED). If it does not, a window the user is looking at keeps showing the popup window over
the tray, and the open conversation produces notifications. `getCurrentWindow().onFocusChanged`
is not used.
**Fix:** Combine the sources: `focused = tauriFocused && document.visibilityState === 'visible'`,
where `tauriFocused` comes from `onFocusChanged`. Keep the DOM events as a fallback. Check H-items
of the live UAT: tray → open → a new message in the open conversation gives no notification.

### U-WR-07: Trackly browser: toasts render only on the chat screen; elsewhere items pile up without timers

**File:** `ui/src/features/chat/chatNotify.svelte.ts:102-110, 122-134`; `ui/src/features/chat/ChatScreen.svelte:52-61`
**Issue:** The notifier starts from `chatBadge` (on any screen), but `NotifyToastHost` is mounted
only inside `ChatScreen`. When the tab is focused on «Заявки», the decision is the `toast`
channel, so no browser notification is sent. There is no toast either; only the sound plays (a
sound with nothing visible). Items stay in `notifyState.items` without life timers, because the
timers live in `NotifyStack`. On entering «Чат» the whole stale backlog appears at once. The same
backlog builds up with `notifEnabled=false`, because the bridge passes `enabled: true`.
**Fix:** Either do not raise `toast` while the chat screen is not mounted (pass
`windowFocused: () => appHasFocus() && chatScreenMounted`, so the system channel is used), or
run `dismissNotify` for all items when ChatScreen is not mounted, with a TTL by `createdAt`. With
`!prefs.notifEnabled`, pass `enabled: false` to the notifier rather than only hiding the output.

### U-WR-08: Trackly desktop (Tauri): the system channel is gated by Web Notification permission and never fires

**File:** `ui/src/features/chat/chatNotify.svelte.ts:140-156`
**Issue:** `onSystem` requires `browserNotifyAllowed(browserEnv())`, which checks
`Notification.permission === 'granted'`. In WKWebView `Notification` does not exist
(`supported=false`). In WebView2 the web permission stays `default`, and `armPermissionPrompt`
in Tauri requests the **plugin's** permission, not the web one. So in the desktop Trackly,
the chat sends no system notification when the window is out of focus, even though
`showSystemNotification` supports the Tauri path.
**Fix:** Under `isTauri`, skip `browserNotifyAllowed` and call `showSystemNotification`, which
handles plugin permission itself. Alternatively, make `browserEnv()` treat Tauri as
`supported/granted` based on the plugin.

### U-WR-09: System notifications (Link and browser) are not removed on read or delete (D-12/D-13)

**File:** `link-ui/src/lib/notifyBridge.svelte.ts:148-157`; `packages/chat/src/stores/notifier.svelte.ts:276-284`
**Issue:** For `channel === 'system'`, no `meta` entry is created and the item is not added to
the stack, so `sweep`, `removeMessageCard` and `removeNotifyForConversation` cannot reach it.
There is also no "close" command (only `link_system_notify`). A deleted message keeps its text in
the Windows notification center; a message read in RDS stays as an OS notification. This is not
stated as a limitation in UI-SPEC/CONTEXT.
**Fix:** Keep `systemKeys` → message ids and add `link_system_notify_remove(key)` (Windows:
`ToastNotificationHistory.Remove(tag)`) and `Notification.close()` for the browser. If that is
not feasible, record the limitation explicitly in CONTEXT and in the UAT checklist.

### U-WR-10: The privacy contract of `systemNotify` (T-41.5-85) is now contradicted: message text goes into the OS notification

**File:** `ui/src/lib/platform/systemNotify.ts:6-8` vs `ui/src/features/chat/chatNotify.svelte.ts:145-147`
**Issue:** The module header says «вызывающие передают ТОЛЬКО обезличенный текст… тело сообщения
чата сюда не попадает». `chatNotify` now passes `systemText(item)`, which includes the full name
and up to 160 characters of the message. D-11 allows this for notifications, but the contract in
the code and the threat register were not updated. On Windows the text stays in the notification
center history.
**Fix:** Update the module header and the T-41.5-85 entry in the threat register. Alternatively,
apply D-11 only to Link and keep anonymised text for the browser system channel. In either case,
the decision should be stated explicitly.

### U-WR-11: Link chat host `userId`/`currentUser` is not reactive and is `null` in `offline`

**File:** `link-ui/src/lib/chatHost.ts:11-14, 32, 44-47`; consumer `packages/chat/src/components/ChatShell.svelte:81`
**Issue:** `get(linkStore)` is not a rune dependency. `ChatShell`'s `meId = $derived(getChatHost().userId())`
is computed once. If Link started in `offline` (it has no `user`), `meId` stays `null` after the
connection returns. Your own messages render as someone else's for the whole session, and the
attachment permissions (`currentUser() → null`) are cut, even though the `AttachmentsHost`
contract requires it to be «реактивным».
**Fix:** Keep the last known user in a `$state` (do not reset it on `offline`) and read it from
`userId()`/`currentUser()`:
```ts
const me = $state({ id: null as number | null });
linkStore.subscribe((s) => { if (s.state.kind === 'connected') me.id = s.state.user.id;
  else if (s.state.kind !== 'offline') me.id = null; });
```

### U-WR-12: The «Ещё N уведомлений» bar in the in-window toast does nothing

**File:** `link-ui/src/components/ChatView.svelte:35-43`; `ui/src/features/chat/ChatScreen.svelte:53-61`
**Issue:** `NotifyStack` renders the `.more` button whenever `moreCount > 0`, but `onMore` is not
passed to `NotifyToastHost`, so clicking it has no effect. In the popup window, `more` → Rust
shows the main window; the main window's `onAction` ignores `more`, which is acceptable.
**Fix:** Pass `onMore`, for example to show the hidden cards or open the conversation list.
Otherwise do not render the bar as a button when there is no handler.

## Info

### U-IN-01: Editing an older message in a folded card replaces the "last" text

**File:** `packages/chat/src/stores/notifier.svelte.ts:308-312`
**Issue:** `updateCardText` finds the card by any id in `ids` and writes the text of the edited
message, even if it is not the latest. UI-SPEC §4.3 says «текст последнего».
**Fix:** Store `lastId` in `CardMeta` and update the text only when `id === lastId`.

### U-IN-02: Summary sent to the system channel leaves an orphan `meta` entry

**File:** `packages/chat/src/stores/notifier.svelte.ts:531-539`
**Issue:** `meta.set` runs before `route`. With `channel === 'system'` the item never reaches the
stack, and the entry stays until the user is reset (`convId: 0`, `seq: Infinity`).
**Fix:** Do `meta.set` only for `toast`/`popup`.

### U-IN-03: Folding into a card does not restart the 6 s life timer

**File:** `packages/chat/src/components/NotifyStack.svelte:72-81`
**Issue:** `update` re-creates the countdown only when `ms` changes. During a burst in one
conversation the card disappears 6 s after the **first** message, while new ones keep arriving.
The "no reset" rule (D-13) is about edits, not about new messages.
**Fix:** Include `count` in the parameters and re-arm the timer when `count` grows.

### U-IN-04: Moving the stack between toast and popup restarts timers; `kind=system` hides existing toasts until focus returns

**File:** `link-ui/src/lib/notifyBridge.svelte.ts:89-106`
**Issue:** Each focus change remounts `NotifyStack` in the other window and the timers start
over. With `kind === 'system'`, toasts on screen disappear on blur and come back on focus with a
new 6 s.
**Fix:** Compute the remaining time from `createdAt`, or `dismiss` timed items when the channel
changes.

### U-IN-05: `NotifierView.where` is computed but unused; a second `startNotifier` call silently ignores its `deps`

**File:** `packages/chat/src/stores/notifier.svelte.ts:133, 644-648`
**Fix:** Remove `where`. On a repeat start with different `deps`, log a dev warning.

### U-IN-06: `gen-link-sounds --check` relies on bit-exact `Math.sin/Math.exp`

**File:** `scripts/gen-link-sounds.mjs:18-27, 55-63`
**Issue:** ECMAScript does not require these functions to be bit-exact across engines and
platforms. A ±1 LSB difference after rounding fails the byte-for-byte check.
**Fix:** Compare with a tolerance of ±1 per sample, or check a hash of the committed files.

---

_Reviewed: 2026-12-16T22:02:52Z_
_Reviewer: Claude (gsd-code-reviewer)_
_Depth: standard_

## Fix log

_Исправлено: 2026-12-17, gsd-code-fixer, итерация 1. Объём: R-CR-01, U-CR-03, R-WR-01..R-WR-05._

| ID | Статус | Коммит | Что сделано |
|----|--------|--------|-------------|
| R-CR-01 | fixed: requires human verification | 2e19cab5 | Рукопожатие: Rust хранит последнее состояние стопки (`notify::Gate`), событие `link-notify-state` шлёт только после команды `link_notify_ready`; страница подписывается, забирает накопленное состояние ответом на ready, меряет высоту (`tick` + `getBoundingClientRect`) и сообщает её. Окно показывается только из `resize`, уже на месте и нужного размера. Команд стало 24 (фикстура, `state_contract`). Гейт `check-link-notify`: правило N8. Живая проверка на Windows (первое уведомление после запуска) не выполнялась. |
| U-CR-03 | fixed: requires human verification | 2e19cab5 | Та же причина и тот же фикс, что R-CR-01. |
| R-WR-01 | fixed | 28bed20d | `generate_handler!` обёрнут `commands::guard_invoke`: метка окна сверяется до вызова (`window_may_invoke`). Окну `notify` доступны только `link_notify_ready/resize/action/hide`, окну `main` — остальные. `link_notify_state` дополнительно проверяет `main`. Контрактный тест закрепляет обёртку в `main.rs`. |
| R-WR-02 | fixed | 2f5ceaee | `trackly-att`: тип только из белого списка (jpeg/png/webp/gif/pdf), прочее отдаётся как `application/octet-stream` вложением. `Content-Security-Policy: sandbox; …` стоит на всех ответах, кроме PDF: WebView2 не рендерит PDF в песочнице (41.3, G15). `ACAO: *` заменён на эхо origin-а окна Link из белого списка. Без этого заголовка `fetch` из окна не прочитал бы ответ. |
| R-WR-03 | fixed | 6fe082aa | `notify::clamp_height`: нечисловая и неположительная высота отвергается. Остальные значения ограничены потолком 720 логических px и высотой рабочей области. |
| R-WR-04 | skipped | — | Правка не точечная. Чтобы считать упоминание, добавленное правкой уже прочитанного сообщения, нужен маркер «упоминание увидено» на сервере (миграция V070, счётчик, снятие) **и** клиентский сигнал «увидел». Клиент (`readTracker`) шлёт `im_mark_read` только при росте курсора: гейт `check-chat-read-tracker` T3 запрещает повтор. `im_reactions_seen` принимает только свои сообщения (T-51-10-01). Без клиентской части счётчик либо не загорается (как сейчас), либо не гаснет до следующего прочитанного сообщения. Предлагается отдельный план: endpoint `im_mentions_seen` по образцу `im_reactions_seen`, таблица непрочитанных упоминаний от правки, подтверждение через `setConfirmedListener`. Либо решение в CONTEXT, что поведение намеренное. |
| R-WR-05 | fixed: requires human verification | 20c3c1c4 | `SleepWatch` и момент следующей проверки хранятся в `WsConn`, кадры их не сбрасывают. На Windows сравниваются QPC и `QueryUnbiasedInterruptTime`: шаг стенного времени переподключения не вызывает. На macOS/Linux — стенные часы против `Instant` (шаг стенных часов вперёд даёт одно лишнее переподключение, это задокументировано). Тест с частыми кадрами проверен мутацией. Ветка `cfg(windows)` на macOS не компилировалась: подпись `QueryUnbiasedInterruptTime` сверена по исходникам windows 0.62.2. |

Гейты: `cargo fmt --all -- --check`, `cargo clippy -p link-app -p trackly-app -p trackly-infra --all-targets -D warnings`, `cargo test -p link-app` — зелёные. `pnpm --dir link-ui lint` (layout/state/notify), `svelte-check`, `build` — зелёные. `check-privacy` — PASS. Наборы trackly (`app_server -- im_`, `app_gates`, `infra_tests -- im_`) не запускались: код trackly-app и trackly-infra не менялся, потому что R-WR-04 пропущен.

### Итерация 2 (2026-12-17, gsd-code-fixer): U-CR-01, U-CR-02, U-CR-04, U-WR-01..U-WR-12

| ID | Статус | Коммит | Что сделано |
|----|--------|--------|-------------|
| U-CR-01 | fixed: requires human verification | 463bda9b | В новой беседе новым считается всё чужое после серверного курсора прочтения; строка «добавили» даёт повод всегда (сервер ставит курсор на неё, история до входа уже прочитана). Гейт `check-chat-notifier-behavior` K9: комната (added + упоминание, звук call) и новый диалог (карточка + звук). 2 мутанта. |
| U-CR-02 | fixed: requires human verification | 1cfd2d92 | Очередь настроек вынесена в `packages/link-design/src/prefsSync.ts`. Подтверждённое сервером значение хранится отдельно, ожидающие patch'и накладываются поверх. Эхо `scope=prefs` не отменяет записи и не откатывает переключатели. Чтение, начатое до ответа записи, отбрасывается и повторяется после опустошения очереди. Выход пользователя — отдельная эпоха. `check-link-prefs-mirror` [M4] исполняет модуль на стенде, 4 мутанта. `check-link-state` S6 перенацелен. |
| U-CR-04 | fixed: requires human verification | cd6893f3 | Сообщение с `seq <= lastReadSeq` не даёт ни карточки, ни строки сводки. Сводка хранит свои события и пересчитывается при прочтении, открытии беседы и удалении; при нуле снимается. Карточка снимается только при росте курсора относительно момента показа (`readBase`), поэтому правка-упоминание и «добавили» не исчезают сразу. `sweep()` вызывается после каждого `im_sync` и в конце догонки. Попутно закрыт U-IN-02. K15, 4 мутанта. |
| U-WR-01 | fixed | 87f033ef | `requestCatchUp`: одна догонка за раз. Ресинк во время догонки ставит флаг повтора. K16 + мутант. |
| U-WR-02 | fixed | 9c512d78 | У запросов `im_reactions_unread` есть номера. Ответ, после которого ушёл запрос по той же беседе или по всем, ключи этой беседы не трогает. K17 + мутант. |
| U-WR-03 | fixed | 2b387e6c | `readTracker` помнит просмотренные seq, которые остаются на экране; `reofferSeen` снова отдаёт их в обычное решение после загрузки реакций. Уход из беседы отправляет очередь сразу, смена пользователя её отбрасывает. `check-chat-read-tracker` T15, 2 мутанта. |
| U-WR-04 | fixed | 5e7d854e | У каждого `im_mute` свой номер. Ответ и откат применяются только для последнего запроса. Откат срабатывает, только если в списке всё ещё наше значение, и затем вызывается `scheduleRefresh`. `check-chat-realtime` R10 + мутант. |
| U-WR-05 | fixed | 1cfd2d92 | См. U-CR-02: ошибка снимает только свой patch, остаётся подтверждённое значение плюс ожидающие записи. |
| U-WR-06 | fixed: requires human verification | 3b657529 | Rust на `WindowEvent::Focused` главного окна шлёт `link-window-focus` = показано, не свёрнуто и в фокусе (`runtime::main_window_attended`, юнит-тест). Скрытие в трей шлёт false явно. В `notifyBridge` главный источник — фокус от Rust, DOM остаётся запасным путём. Новых команд нет. `check-link-notify` N10, 3 мутанта. Живая проверка — H16. |
| U-WR-07 | fixed | 8ee77fd1 | «В фокусе» = вкладка в фокусе И смонтирован экран чата. На других экранах событие идёт уведомлением браузера. Уход с экрана чата снимает стопку. `notifEnabled` передаётся уведомителю. B8/B12, 3 мутанта; проверки в приёмниках помечены как эквивалентные мутанты второго слоя. |
| U-WR-08 | fixed | 0b26931a, 1d076b79 | В объёме фазы (D-16 переиспользует `systemNotify` с путём Tauri). В десктопе мост не требует web-разрешения Notification: разрешение плагина проверяет `showSystemNotification`. Добавлен `isDesktopApp()`, заглушка в `check-chat-realtime` обновлена. B11 + мутант. |
| U-WR-09 | skipped (ограничение задокументировано) | 55d99f95 | Снятие системных уведомлений не реализовано: нет команды снятия; `tauri-winrt-notification` 0.8 не ставит тег обычному тосту; браузерная обёртка не отдаёт `Notification`. Записано в 51-CONTEXT (deferred) и в HUMAN-UAT H15. Там же добавлены H16 и H17 для U-WR-06, U-CR-01 и U-CR-04. |
| U-WR-10 | fixed | 78ec8bf6 | Шапка `systemNotify.ts` описывает обе политики (заявки — T-41.5-85, IM — D-11). Заметка внесена в 41.5-SECURITY T-41.5-85. Поведение не менялось. |
| U-WR-11 | fixed | feac75de | Пользователь хоста чата и вложений хранится в `$state` (`linkUser.svelte.ts`); в offline не сбрасывается. `check-link-state` S8, 3 мутанта. |
| U-WR-12 | fixed | 0a5a7cdc | Полоса «Ещё N» рисуется кнопкой только при `onMore` (окно уведомления); в остальных случаях это подпись. `check-link-notify` N9 + мутант. |

Гейты итерации 2: `pnpm --dir link-ui lint`, `svelte-check`, `build` — зелёные. `pnpm --dir ui svelte-check` — 0 ошибок. Полный `pnpm --dir ui lint` — exit 0 (первый прогон упал на заглушке `check-chat-realtime`, исправлено в 1d076b79, повторный прогон зелёный). `pnpm --dir ui exec vite build` — ок. Node v20.11.0 (`--selftest` и обычный прогон): `check-chat-notifier-behavior`, `check-link-prefs-mirror`, `check-chat-read-tracker`, `check-chat-realtime`, `check-chat-browser-notify` — зелёные. `cargo fmt --check`, `cargo clippy -p link-app --all-targets -D warnings`, `cargo test -p link-app` — зелёные. `check-privacy` — PASS перед каждым коммитом.
