syntax between {
    x=expr "from" lo=expr "through" hi=expr => lo <= x and x <= hi;
}
part 1 = between { 7 from 3 through 9 }
