type Instruction = Mark(Int, Int) | FoldX(Int) | FoldY(Int)

let point = pattern { x=int "," y=int; }
let vertical = pattern { "fold x=" int; }
let horizontal = pattern { "fold y=" int; }
let instruction = match {
    point(p) => Mark(p.x, p.y);
    vertical(k) => FoldX(k);
    horizontal(k) => FoldY(k);
    _ => fail("expected a point or fold instruction");
}

fn reflect(_ n: Int, _ crease: Int) {
    if n > crease { 2 * crease - n } else { n }
}

let lines = #resource("sheet.txt").parse { lines { rest } }
var dots: Set<(Int, Int)> = set([])
var counts: List<Int> = []
for line in lines {
    match instruction(line) {
        Mark(x, y) => { dots.add((x, y)); continue };
        FoldX(k) => dots = dots.map { ((x, y)) => (reflect(x, k), y) }.to_set();
        FoldY(k) => dots = dots.map { ((x, y)) => (x, reflect(y, k)) }.to_set();
    }
    counts.push(dots.len())
}
part 1 = counts[0]
part 2 = dots.len()
