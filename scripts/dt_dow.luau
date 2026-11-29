-- Day of week of each NYC 311 request's "Created Date".
-- Used by the `luau_dateformat` benchmark, paired with `py_dateformat` (dt_format_py.py),
-- which computes the same single column. It times LuaDate (pure Luau) against Python's
-- datetime (C), so it compares the date libraries as much as the interpreters.
-- Like dt_format_py.py, an empty or unparseable date gives "" instead of failing the run.
local date = require "./date"

local created = col["Created Date"]
if created == "" then
    return ""
end
local ok, parsed = pcall(date, created)
if not ok then
    return ""
end
return parsed:fmt("%a")
