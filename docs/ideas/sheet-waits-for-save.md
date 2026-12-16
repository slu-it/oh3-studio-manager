# Idea: the studio and booking type sheets wait for their save too

Not decided. The booking sheet stays open until the worker confirms its save and shows a failure itself (ADR 0008,
amendment 2026-12-16); the studio sheet and the booking type sheet still close at once and leave a failure to the
banner, so a refused save loses what was typed. The same answer (an id per attempt, locked while waiting, a message
above the buttons) would fit them.

Related: ADR 0008, `docs/features/calendar.md` (the booking sheet), `docs/features/studios.md`,
`docs/features/booking-types.md`.
