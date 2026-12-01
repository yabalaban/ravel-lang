type Event = Pulse(Int) | Quiet | Listen

let event = pattern {
    "pulse(" n=int ")" => Pulse(n);
    "quiet()" => Quiet;
    "listen()" => Listen;
}

let events = #resource("tape.txt").scan { event }
part 1 = sum(events.select { Pulse(n) => n })

var listening = true
var heard = 0
for e in events {
    match e {
        Quiet => listening = false;
        Listen => listening = true;
        Pulse(n) where listening => heard += n;
        _ => ();
    }
}
part 2 = heard
