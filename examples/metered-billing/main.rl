import { tariff, charge } from "./rates.rl"

let rates = tariff {
    band 10 at 5;
    band 20 at 3;
}
let usage = #resource("meters.txt").parse { lines { int } }
let bills = usage.map { n => charge(n, rates, overflow: 2) }

part 1 = sum(bills)
part 2 = bills.max()
