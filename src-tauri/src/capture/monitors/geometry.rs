use super::Rect;

// Partition only when several occupied desktops converge on the same screen.
pub(super) fn zone(mut area: Rect, index: usize, count: usize) -> Rect {
    if count <= 1 {
        return area;
    }
    let cols = ((count as f64 * area.width / area.height).sqrt().round() as usize).clamp(1, count);
    let rows = count.div_ceil(cols);
    let row = index / cols;
    area.width /= cols.min(count - row * cols) as f64;
    area.height /= rows as f64;
    area.x += area.width * (index % cols) as f64;
    area.y += area.height * row as f64;
    area
}

pub(super) fn fit(b: Rect, source: Rect, dest: Rect) -> Rect {
    // Work areas already use the platform's desktop units. Applying DPI again
    // would double scale Retina points or physical Win32 pixels.
    fn axis(p: f64, n: f64, a: f64, len: f64, x: f64, total: f64, min: f64) -> (f64, f64) {
        let size = (n * total / len).round().max(min.min(n)).min(total);
        let start = ((p - a) * total / len).round() + x;
        (start.clamp(x, x + (total - size).max(0.)), size)
    }
    let (x, width) = axis(
        b.x,
        b.width,
        source.x,
        source.width,
        dest.x,
        dest.width,
        300.,
    );
    let (y, height) = axis(
        b.y,
        b.height,
        source.y,
        source.height,
        dest.y,
        dest.height,
        200.,
    );
    Rect {
        x,
        y,
        width,
        height,
    }
}
