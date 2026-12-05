# ADR 0006: A Lock must be enforced; an unenforceable lock quits

Date: 2026-12-05
Status: Accepted
Related: ADR 0005, CONTEXT.md ("Enforcement"), incident 2026-12-05

## Context

On 2026-12-05 the app reported and held `is_locked = true` while its session
event tap was delivering no input: the machine had been through a screen
lock/unlock and a secure-input episode, the tap was still present, and no
disable callback was guaranteed. The passphrase path (the tap callback) was
therefore dead, Cmd-Tab selected the app, and Cmd-Q quit it. The only
escapes were external kill/reboot.

`is_locked` is pure state; nothing reconciled it with whether the tap was
actually enforcing. A re-enable failure was logged and dropped, leaving a
lock with no retry and making ADR 0005 §4's quit-on-restart-failure rule
unreachable for that path.

## Decision

1. **Enforcement is part of the Lock invariant.** A lock whose event tap is
   not intercepting input is a fault, not a safe state.

2. **Repair is automatic and layered.** On screen lock → unlock, or secure
   input → off while the screen is unlocked, a locked app forces a full
   tap stop+restart (a re-enable alone cannot be trusted: the tap may
   report enabled while silent). While the screen is unlocked, the tray
   also polls `CGEventTapIsEnabled` and re-enables or restarts a disabled
   tap. A re-enable path that cannot recover now reports `RestartFailed`
   instead of swallowing the error.

3. **An unenforceable lock quits.** Any failed repair follows ADR 0005's
   pattern: one notification, then exit. There is no deferral behind screen
   lock or secure input — the notification may be queued until unlock, an
   accepted cost.

4. **Activation policy is unchanged.** The app stays `Regular`; the
   accidental Cmd-Tab/Cmd-Q surface is removed by enforcement, not by
   hiding the app.

## Consequences

- The tap restarts on every unlock/secure-input transition while locked;
  each restart creates a new WindowServer connection, but these transitions
  are rare (contrast the per-callback path the tap itself avoids).
- Window-flow dialogs run their own event loop, so sampling pauses while
  one is open. On return the tray resyncs the transition baselines and, if
  still locked, forces one conservative restart — a screen or secure-input
  episode may have both started and ended inside the gap.
- While the macOS screen is locked, the periodic health repair does not run
  (input cannot reach applications there); the unlock transition covers the
  span.
- A repair failure while the screen is locked quits with a notification the
  user may only see after unlocking. Accepted: staying in a dead-tap lock
  is worse.
- The health poll runs every 500 ms while unlocked and reads one session
  dictionary key plus the secure-input flag; no tap or WindowServer calls
  are made unless the tap reports disabled.
