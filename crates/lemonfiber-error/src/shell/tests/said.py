"""Says each argument it was started with, one a line, by the numbers of its letters."""
import sys

for argument in sys.argv[1:]:
    print("said", *(ord(letter) for letter in argument))
