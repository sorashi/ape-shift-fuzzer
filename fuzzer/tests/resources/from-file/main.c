#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int main(int argc, char *argv[])
{
    int n = 10;
    char *buffer;

    if (argc < 2)
    {
        printf("Please provide a file name.\n");
        exit(0);
    }

    char *filename = argv[1];

    FILE *file = fopen(filename, "r");
    if (!file)
    {
        printf("Impossible to open %s.\n", filename);
        exit(0);
    }

    fscanf(file, "%d ", &n);

    buffer = (char *)malloc(n); // if we want to allocate too much, it might also fail.

    int read = fread(buffer, sizeof(char), n, file); // we also might read past the file
    printf("Size is %d\n", strlen(buffer));
    printf("Read %d characters: %s\n", n, buffer);
    return 0;
}
