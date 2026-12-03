type Operand = Literal(Int) | Register(Text)
type Instruction = SetReg(Text, Operand) | Add(Text, Operand) | Jnz(Operand, Operand)

local let operand = pattern {
    n=int => Literal(n);
    r=ident => Register(r);
}

let instruction = pattern {
    "set " dst=ident " " src=operand => SetReg(dst, src);
    "add " dst=ident " " src=operand => Add(dst, src);
    "jnz " test=operand " " off=operand => Jnz(test, off);
}
