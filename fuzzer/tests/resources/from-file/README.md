# From file

The program requires a file name to be passed as its first argument.

It first reads a number from a file and then reads the corresponding number of characters from the file.

If it reads too many characters from the file, it will entail a buffer overflow. ASAN will detect it as a heap buffer overflow
as `buffer` is allocated with `malloc`, on the heap.
