#!/usr/bin/env bash
# cargo's target runner for the mutants task, on Linux only. A mutant can make a test allocate
# without end (a loop that pushes onto a Vec); on a CI runner that used all the memory and the
# runner stopped the whole shard, with no record of the mutant. With the address space capped,
# such a mutant fails its own test, which counts as caught. A test binary runs through this file,
# a build does not, so rustc keeps its memory: a capped build would mark a mutant unviable.
ulimit -v "${ROTTER_MUTANTS_TEST_KIB:-6291456}" || exit 1
exec "$@"
