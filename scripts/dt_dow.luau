-- Day of week of each NYC 311 request's "Created Date".
-- Used by the `luau_dateformat` benchmark, paired with `py_dateformat` (dt_format_py.py),
-- which computes the same single column. It times LuaDate (pure Luau) against Python's
-- datetime (C), so it compares the date libraries as much as the interpreters.
local date = require "./date"

if string.len(col["Created Date"]) == 0 then
    return ""
end
return date(col["Created Date"]):fmt("%a")
