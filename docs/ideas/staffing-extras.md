# Idea: staffing extras

Not decided. Left out of the staffing round (ADR 0018) on purpose: one number of people working, one flag per type (since ADR 0023 a planning role per type).

- **People working per weekday or per date:** the studio is staffed differently on a Saturday or in the holidays. A table
  by weekday with a date that overrides it. To decide: where the user edits it (the Planning tab grows a week or a
  calendar), and which day's number applies to an entry that runs over midnight.
- **A daily conflict count in the day header:** the calendar's day and week headers say "2 conflicts" so that a crowded
  day is seen without opening it. To decide: the header's room at 800 pt and what counts (marks, or entries with a mark).
- **Naming the people on duty and assigning them to entries:** a list of people of their own instead of a number, who works
  on which day, and a person on each entry that needs one. The conflict rule then asks "is this person busy" instead of
  "are there enough people". This is the same list as the photographers on a booking in [customer and booking
  extras](customer-and-booking-extras.md): decide them together.
- **A type needing more than one person:** the role "binds a person" gets a count (a shoot with an assistant needs two). The busy count
  of ADR 0018 then adds the type's number instead of one per entry.
