// Fixture for the timeout case (B-FAILURE): nested loops sized to keep the compiler busy far
// longer than any timeout the probe is run with, without allocating a large range.
#{
  let total = 0
  for a in range(100000) {
    for b in range(100000) {
      total += calc.rem(a + b, 7)
    }
  }
  [#total]
}
