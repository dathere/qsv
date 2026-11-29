-- Euclidean distance (in degrees) of each NYC 311 request from City Hall.
-- Used by the `luau_distance` benchmark; distance_py.py does the same work, step for step,
-- for `py_distance`, so the pair compares Luau and Python on per-row parsing and arithmetic.
local latitude = col["Latitude"]
local longitude = col["Longitude"]
if latitude == "" or longitude == "" then
    return ""
end
local lat = tonumber(latitude)
local lon = tonumber(longitude)
if not lat or not lon then
    return ""
end
return string.format("%.6f", math.sqrt((lat - 40.7128) ^ 2 + (lon + 74.006) ^ 2))
