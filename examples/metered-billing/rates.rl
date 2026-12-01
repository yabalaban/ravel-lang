export type Band = { units: Int, price: Int }

export syntax tariff {
    rows=many { "band" size=expr "at" price=expr ";" => Band { units: size, price: price }; }
    => rows;
}

export fn charge(_ usage: Int, _ bands: List<Band>, overflow price: Int) {
    if usage < 0 { fail("usage must be nonnegative") }
    var left = usage
    var total = 0
    for band in bands {
        let used = if left < band.units { left } else { band.units }
        total += used * band.price
        left -= used
    }
    total + left * price
}
