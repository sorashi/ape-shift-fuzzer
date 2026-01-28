#include "./include/something.c"
#include "./other.c"
#include <stdio.h>

int fun(void);

int main() {
  int a = larger(42, 12);
  int b = larger(13, 106);
  int c;
  if (a > b) {
    c = a - b;
  } else {
    c = add(a, b);
  }
  printf("%d\n", c);
}
