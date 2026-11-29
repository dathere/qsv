# Python equivalent of distance.luau for the qsv benchmarks.
# Used by the `py_distance` benchmark, paired with `luau_distance`, to compare the Python
# interpreter against Luau on per-row parsing and arithmetic: the Euclidean distance (in
# degrees) of each NYC 311 request from City Hall.
#
# Rows without coordinates return "", like distance.luau.
import math


def distance(latitude, longitude):
    try:
        lat = float(latitude)
        lon = float(longitude)
    except ValueError:
        return ""
    return "%.6f" % math.sqrt((lat - 40.7128) ** 2 + (lon + 74.006) ** 2)
