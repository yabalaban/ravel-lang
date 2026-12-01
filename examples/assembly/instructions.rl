export type Operand = Literal(Int) | Register(Text)
export type Instruction = SetReg(Text, Operand) | Add(Text, Operand) | Jnz(Operand, Operand)

let operand = pattern {
    n=int => Literal(n);
    r=ident => Register(r);
}

export let instruction = pattern {
    "set " dst=ident " " src=operand => SetReg(dst, src);
    "add " dst=ident " " src=operand => Add(dst, src);
    "jnz " test=operand " " off=operand => Jnz(test, off);
}
