fn marker(_ signal: List<Char>, _ width: Int) -> Int {
    let frames = signal.windows(width)
    for i in frames.indices() {
        if frames[i].to_set().len() == width { return i + width }
    }
    fail("no distinct window of the requested width")
}

let signal = #resource("signal.txt").parse { line { chars } }
part 1 = marker(signal, 4)
part 2 = marker(signal, 7)
