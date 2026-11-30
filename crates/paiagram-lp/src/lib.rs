use good_lp::{Solution, SolverModel, default_solver, variable, variables};

struct SolveSolution {}

/// Returns the solution to solving train dispatches
fn solve() -> SolveSolution {
    // Create variables in a readable format with a macro...
    variables! {
       vars:
           a <= 1;
           2 <= b <= 4;
    }
    // ... or add variables programmatically
    vars.add(variable().min(2).max(9));

    let solution = vars
        .maximise(10 * (a - b / 5) - b)
        .using(default_solver)
        .with(a + 2. << b) // or (a + 2).leq(b)
        .with(1 + a >> 4. - b)
        .solve();

    // assert_float_eq!(solution.value(a), 1., abs <= 1e-8);
    // assert_float_eq!(solution.value(b), 3., abs <= 1e-8);
    todo!()
}
