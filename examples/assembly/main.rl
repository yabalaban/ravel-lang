import { Operand, Instruction, instruction } from "./instructions.rl"

let program = #resource("program.txt").parse { lines { instruction } }
var regs: Map<Text, Int> = {}
var pc = 0
let read = match {
    Literal(n) => n;
    Register(r) => regs[r, default: 0];
}

while pc in program.indices() {
    var advance = 1
    match program[pc] {
        SetReg(dst, source) => regs[dst] = read(source);
        Add(dst, source) => regs[dst, default: 0] += read(source);
        Jnz(test, offset) => advance = if read(test) == 0 { 1 } else { read(offset) };
    }
    pc += advance
}

part 1 = regs["answer"]
