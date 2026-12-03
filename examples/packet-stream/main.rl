type Packet<T> = { value: T, copies: Int }
type Stream<T> = { packets: List<Packet<T>> }

extension fn iter(self: Stream<_>) {
    let packets = self.packets.iter()
    var current = None
    var remaining = 0
    { () =>
        while remaining == 0 {
            if case Some(packet) = packets() {
                if packet.copies < 0 { fail("negative repeat count") }
                current = Some(packet.value)
                remaining = packet.copies
            } else { return None }
        }
        remaining -= 1
        current
    }
}

let packet = pattern { n=int "x" v=int => Packet { value: v, copies: n }; }
let stream = Stream { packets: #resource("packets.txt").parse { lines { packet } } }

part 1 = sum(stream.take(4))
part 2 = sum(stream.take(8))
