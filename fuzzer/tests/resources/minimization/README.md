# To test your minimization algorithm

The program fails [^1] if the string it gets on stdin does not contain at least an open parenthesis '(' before a close parenthesis ')'.

You are unlikely to generate directly an input file containing "()" but the minimization should reduce any example failing there to "()".

The program does not bound the number of characters it reads from the stdandard input as it uses `scanf` without specifying a width, so large enough inputs
will make the program fail with a buffer overflow, that should be catchable with ASAN.

```bash
warning: the `gets' function is dangerous and should not be used.
```

[^1]: it returns 1 instead of the usual 0 indicating success.
