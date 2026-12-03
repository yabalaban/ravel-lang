fn marker(_ signal: List<Char>, _ width: Int) -> Int {
    var index = width
    for frame in signal.windows_view(width) {
        if frame.to_set().len() == width { return index }
        index += 1
    }
    fail("no distinct window of the requested width")
}

let signal = #resource("signal.txt").parse { line { chars } }
part 1 = marker(signal, 4)
part 2 = marker(signal, 7)
