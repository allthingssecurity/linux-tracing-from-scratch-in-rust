//! A flame graph: one box per function on the stacks, as wide as its share
//! of the samples, with the functions it called stacked on top of it.
//! The result is an SVG picture, a text file any web browser can show.

const WIDTH: f64 = 1200.0;
const ROW: usize = 18; // the height of a row of boxes

/// A warm color for a name: the same name, the same color.
fn color(name: &str) -> String {
    let hash = name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32));
    format!("rgb({},{},60)", 200 + hash % 56, 80 + (hash >> 8) % 140)
}

/// Draw the boxes for the stacks that share their first `depth` names,
/// from left to right, starting at `x`. Stacks are sorted, so the ones
/// with the same name at `depth` come one after another.
fn boxes(svg: &mut String, stacks: &[&Vec<String>], depth: usize, mut x: f64, scale: f64, height: usize) {
    let mut i = 0;
    while i < stacks.len() {
        if stacks[i].len() <= depth {
            i += 1;
            continue;
        }
        let name = &stacks[i][depth];
        let same = stacks[i..].iter().take_while(|s| s.len() > depth && &s[depth] == name).count();
        let width = same as f64 * scale;
        let y = height - (depth + 1) * ROW;
        svg.push_str(&format!(
            "<rect x=\"{x:.1}\" y=\"{y}\" width=\"{width:.1}\" height=\"{}\" fill=\"{}\"><title>{name}: {}</title></rect>\n",
            ROW - 1,
            color(name),
            crate::count(same, "sample")
        ));
        if width > 8.0 * name.len() as f64 {
            svg.push_str(&format!("<text x=\"{:.1}\" y=\"{}\">{name}</text>\n", x + 3.0, y + 13));
        }
        boxes(svg, &stacks[i..i + same], depth + 1, x, scale, height);
        x += width;
        i += same;
    }
}

/// The whole picture, as SVG text.
pub fn draw(title: &str, stacks: &[Vec<String>]) -> String {
    let mut sorted: Vec<&Vec<String>> = stacks.iter().collect();
    sorted.sort();
    let deepest = stacks.iter().map(|s| s.len()).max().unwrap_or(0);
    let height = (deepest + 2) * ROW;
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{WIDTH}\" height=\"{height}\" \
         font-family=\"monospace\" font-size=\"12\">\n<text x=\"4\" y=\"14\">Flame graph: {title}</text>\n"
    );
    boxes(&mut svg, &sorted, 0, 0.0, WIDTH / stacks.len().max(1) as f64, height);
    svg.push_str("</svg>\n");
    svg
}
