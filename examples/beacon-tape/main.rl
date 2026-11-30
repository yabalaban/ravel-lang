type Event = Pulse(Int) | Quiet | Listen

let event = grammar {
    "pulse(" n=int ")" => Pulse(n);
    "quiet()" => Quiet;
    "listen()" => Listen;
}

let events = #resource("tape.txt").scan { event }
let reading = match {
    Pulse(n) => n;
    _ => 0;
}
part 1 = sum(events.map(reading))

var listening = true
var heard = 0
for e in events {
    match e {
        Quiet => listening = false;
        Listen => listening = true;
        Pulse(n) => { if listening { heard += n } };
    }
}
part 2 = heard
