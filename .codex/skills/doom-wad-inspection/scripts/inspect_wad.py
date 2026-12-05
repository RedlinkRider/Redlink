#!/usr/bin/env python3
"""Read directory and classic Doom map records without modifying the WAD."""

import argparse
import math
import struct
from pathlib import Path

CLASSIC_LUMPS = {
    "THINGS": "5h", "LINEDEFS": "7H", "SIDEDEFS": "hh8s8s8sH",
    "VERTEXES": "hh", "SEGS": "6H", "SSECTORS": "2H",
    "NODES": "12h2H", "SECTORS": "hh8s8shhh",
}


def name(raw):
    return raw.split(b"\0", 1)[0].decode("ascii", errors="replace")


def wad_directory(data):
    if len(data) < 12:
        raise ValueError("truncated WAD header")
    magic, count, offset = struct.unpack_from("<4sII", data)
    if magic not in (b"IWAD", b"PWAD") or offset + 16 * count > len(data):
        raise ValueError("invalid WAD header or directory bounds")
    entries = []
    for pos, size, raw_name in struct.iter_unpack(
        "<II8s", data[offset:offset + 16 * count]
    ):
        if size and pos + size > len(data):
            raise ValueError(f"{name(raw_name)} extends past the end of the WAD")
        entries.append((name(raw_name), pos, size))
    return magic.decode(), entries


def load_map(data, entries, marker):
    starts = [i for i, (label, _, _) in enumerate(entries[:-1])
              if label == marker and entries[i + 1][0] in ("THINGS", "TEXTMAP")]
    if not starts:
        raise ValueError(f"map marker {marker} not found")
    start = starts[-1]
    group = dict((label, (pos, size))
                 for label, pos, size in entries[start + 1:start + 11])
    if entries[start + 1][0] == "TEXTMAP" or (
        len(entries) > start + 11 and entries[start + 11][0] == "BEHAVIOR"
    ):
        raise ValueError("this probe expects classic Doom binary map records")
    if not CLASSIC_LUMPS.keys() <= group.keys():
        raise ValueError("classic map lump group is incomplete")
    result = {}
    for label, fmt in CLASSIC_LUMPS.items():
        pos, size = group[label]
        raw = data[pos:pos + size]
        if label == "NODES" and raw.startswith((b"xNd4", b"XNOD", b"ZNOD",
                                                b"XGLN", b"ZGLN", b"XGL2",
                                                b"ZGL2", b"XGL3", b"ZGL3")):
            raise ValueError("extended BSP nodes require a map-aware loader")
        if label == "SSECTORS" and raw[:4] in (
            b"XGLN", b"ZGLN", b"XGL2", b"ZGL2", b"XGL3", b"ZGL3"
        ):
            raise ValueError("extended subsectors require a map-aware loader")
        result[label] = list(struct.iter_unpack("<" + fmt, raw))
    return result


def leaf_at(records, point):
    nodes = records["NODES"]
    if not nodes:
        if len(records["SSECTORS"]) == 1:
            return 0
        raise ValueError("no BSP root")
    child = len(nodes) - 1
    visited = set()
    while child < 0x8000:
        if child in visited:
            raise ValueError("cyclic BSP")
        visited.add(child)
        node = nodes[child]
        x, y, dx, dy = node[:4]
        cross = (point[0] - x) * dy - (point[1] - y) * dx
        # Match Doom's tie rules on horizontal and vertical partitions.
        if dx == 0:
            side = int((point[0] <= x) == (dy > 0))
        elif dy == 0:
            side = int((point[1] <= y) == (dx < 0))
        else:
            side = int(cross <= 0)
        child = node[12 + side]
    return child & 0x7fff


def leaf_info(records, point):
    leaf = leaf_at(records, point)
    count, first = records["SSECTORS"][leaf]
    result = []
    for _, _, _, line, side, _ in records["SEGS"][first:first + count]:
        if side > 1:
            raise ValueError(f"invalid seg side {side}")
        front, back = records["LINEDEFS"][line][-2:]
        index = (front, back)[side]
        if index != 0xffff:
            result.append((line, side, records["SIDEDEFS"][index][-1]))
    return leaf, result


def sector_info(records, sector):
    floor, ceiling, lower, upper, light, special, tag = records["SECTORS"][sector]
    return (f"sector {sector}: floor={floor} {name(lower)}, "
            f"ceiling={ceiling} {name(upper)}, light={light}, special={special}, tag={tag}")


def distance(point, a, b):
    dx, dy = b[0] - a[0], b[1] - a[1]
    length_sq = dx * dx + dy * dy
    dot = (point[0] - a[0]) * dx + (point[1] - a[1]) * dy
    t = min(1.0, max(0.0, dot / length_sq)) if length_sq else 0.0
    return math.dist(point, (a[0] + t * dx, a[1] + t * dy))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wad", type=Path)
    parser.add_argument("--list", action="store_true", help="list map markers")
    parser.add_argument("--lumps", action="store_true", help="list directory entries")
    parser.add_argument("--map", type=str.upper, dest="marker")
    parser.add_argument("--point", type=float, nargs=2, metavar=("X", "Y"))
    parser.add_argument("--radius", type=float, default=64)
    parser.add_argument("--walk", type=float, nargs=2, metavar=("ANGLE", "DISTANCE"))
    parser.add_argument("--step", type=float, default=1.0)
    args = parser.parse_args()
    try:
        if not math.isfinite(args.radius) or args.radius < 0:
            raise ValueError("radius must be finite and nonnegative")
        data = args.wad.read_bytes()
        magic, entries = wad_directory(data)
        print(f"{magic} {args.wad}: {len(entries)} directory entries")
        if args.lumps:
            for index, (label, pos, size) in enumerate(entries):
                print(f"{index:5} {label:8} {pos:10} {size:10}")
        if args.list or not (args.marker or args.lumps):
            for entry, following in zip(entries, entries[1:]):
                if following[0] in ("THINGS", "TEXTMAP"):
                    print(entry[0])
        if not args.marker:
            return
        records = load_map(data, entries, args.marker)
        start = next((thing for thing in records["THINGS"] if thing[3] == 1), None)
        print(f"{args.marker}: player-one start {start[:3] if start else 'absent'}")
        point = tuple(args.point) if args.point else start[:2] if start else None
        if point is None or any(not math.isfinite(value) for value in point):
            raise ValueError("provide a finite --point X Y")
        leaf, segs = leaf_info(records, point)
        print(f"point {point}: leaf {leaf}; (linedef, side, sector) = {segs}")
        for sector in dict.fromkeys(seg[2] for seg in segs):
            print(sector_info(records, sector))
        nearby = []
        for i, (start_id, end_id, flags, special, tag, front, back) in enumerate(records["LINEDEFS"]):
            a, b = records["VERTEXES"][start_id], records["VERTEXES"][end_id]
            separation = distance(point, a, b)
            if separation <= args.radius:
                sides = [
                    None if side == 0xffff else (
                        records["SIDEDEFS"][side][-1],
                        tuple(name(tex) for tex in records["SIDEDEFS"][side][2:5]),
                    )
                    for side in (front, back)
                ]
                nearby.append((separation, i, a, b, flags, special, tag, sides))
        for separation, i, a, b, flags, special, tag, sides in sorted(nearby):
            print(f"line {i}: d={separation:.3f} {a} -> {b}, flags=0x{flags:x}, "
                  f"special={special}, tag={tag}, sides (sector, upper/lower/mid)={sides}")
        if args.walk:
            heading, length = args.walk
            if (not all(math.isfinite(v) for v in (heading, length, args.step))
                    or args.step <= 0 or length < 0
                    or length / args.step > 1_000_000):
                raise ValueError("walk requires finite values and at most one million steps")
            angle = math.radians(heading)
            last = None
            for index in range(math.ceil(length / args.step) + 1):
                d = min(length, index * args.step)
                sample = (point[0] + math.cos(angle) * d, point[1] + math.sin(angle) * d)
                leaf, segs = leaf_info(records, sample)
                sector = segs[0][2] if segs else None
                if (leaf, sector) != last:
                    detail = sector_info(records, sector) if sector is not None else "no sector"
                    print(f"walk {d:.3f} ({sample[0]:.3f}, {sample[1]:.3f}): leaf {leaf}, {detail}")
                    last = leaf, sector
    except (OSError, ValueError, IndexError, struct.error) as error:
        parser.exit(1, f"{error}\n")


if __name__ == "__main__":
    main()
