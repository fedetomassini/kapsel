# Performance

No current reproducible performance baseline is established for the native implementation.
Historical timings from the retired UI do not measure the current application.

Measure startup, filtering, list rendering and background operations separately, recording hardware,
compiler/profile, display scale and dataset size. Do not infer end-to-end responsiveness or memory
usage from pure search timings or GPU rendering alone.

The old catalog benchmark command is retired. Profiling and a current baseline remain future work.
