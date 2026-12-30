"""Estimate logical attachments and prospective fixed-capacity light lists offline."""
import argparse
import json


def positive(value):
    n = int(value)
    if n <= 0:
        raise argparse.ArgumentTypeError('expected a positive integer')
    return n


def estimate(width, height, tile, slices, capacity):
    # See xd-render/src/forward/targets.rs. Excludes optional mirror, shadows,
    # presentation, mip chains, padding and all driver-managed allocations.
    hdr, depth, samples = 8, 4, 4
    base = width * height * (samples * (hdr + depth) + hdr)
    extra = width * height * (samples + 2) * hdr
    budget = 96 * 1024**2  # W1 design target for transient attachments + history
    cols = (width + tile - 1) // tile
    rows = (height + tile - 1) // tile

    def attachments(size):
        return dict(bytes=size, mib=round(size / 1024**2, 2),
                    remaining_before_history_bytes=budget - size)

    def lists(z):
        cells = cols * rows * z
        size = cells * (8 + capacity * 4)  # u32 offset, count and light IDs
        return dict(cells=cells, bytes=size, mib=round(size / 1024**2, 2))

    return dict(scope='logical_estimate', width=width, height=height,
                transient_and_history_budget_bytes=budget,
                attachments=dict(standard=attachments(base), illustration=attachments(base+extra),
                                 diffusion=attachments(base+extra)),
                proposed_lists=dict(tile=tile, columns=cols, rows=rows, slices=slices,
                                    capacity=capacity, tiled=lists(1), clustered=lists(slices)))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name, default in [('width', 1920), ('height', 1080), ('tile', 16),
                          ('slices', 24), ('capacity', 64)]:
        parser.add_argument('--'+name, type=positive, default=default)
    print(json.dumps(estimate(**vars(parser.parse_args()))))
