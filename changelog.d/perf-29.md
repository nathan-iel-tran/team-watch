A closed event-stream client now frees its slot at once instead of after the next write, so a reloaded page is no longer refused with `503` for up to 10 s.
