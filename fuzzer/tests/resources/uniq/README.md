# uniq

A more realistic program than the C toy examples in `random-fuzzing`.

Useful to compare the speed of coverage by your fuzzer with various power schedules (and even with the blackbox fuzzer of task 2).

The code of `uniq` is taken from this [alternative from GNU Coreutils](https://github.com/dcantrell/bsdutils/tree/master/src/uniq) using code from BSD. They use the [meson build system](https://mesonbuild.com/) but `uniq` is only one file so you can compile it directly with `gcc` or ` clang`.

You can communicate to `uniq` with your fuzzer by using a file or the standard input. For instance, with the standard input:

```bash
$ printf "a\na\n" | ./uniq
a
```