let board = "S..\n..E".parse { lines { chars } }.grid()
let exit = board.only_position('E')

part 1 = exit
part 2 = board[exit + West.step()]
