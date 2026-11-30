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
        SetReg(dst, read(n)) => regs[dst] = n;
        Add(dst, read(n)) => regs[dst, default: 0] += n;
        Jnz(read(0), _) => advance = 1;
        Jnz(_, read(n)) => advance = n;
    }
    pc += advance
}

part 1 = regs["answer"]
