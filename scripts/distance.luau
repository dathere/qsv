-- Euclidean distance (in degrees) of each NYC 311 request from City Hall.
-- Used by the `luau_distance` benchmark; distance_py.py does the same work for `py_distance`,
-- so the pair compares the Luau and Python interpreters on per-row parsing and arithmetic.
local lat = tonumber(col["Latitude"])
local lon = tonumber(col["Longitude"])
if not lat or not lon then
    return ""
end
return string.format("%.6f", math.sqrt((lat - 40.7128) ^ 2 + (lon + 74.006) ^ 2))
