#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int check_parenthesis(const char *s)
{
    char *pos_open = strchr(s, '(');
    char *pos_close = strchr(s, ')');

    return pos_open != NULL && pos_close != NULL && pos_open < pos_close;
}

int main(int argc, char *argv[])
{
    char buffer[1000];

    scanf("%s", buffer); // Happily leads to buffer overflow

    if (check_parenthesis(buffer))
    {
        printf("Found matching parenthesis in the input.\n");
        exit(1);
    }

    printf("Did not find matching parenthesis in the input.\n");

    return 0;
}
