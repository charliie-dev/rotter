// tree-sitter-yaml 0.7.2 with its external scanner's state bounded to the parser's buffer
// (issue #28). The scanner writes a 10-byte header, then 4 bytes per open indentation level, and
// checks the size only before each level: from 254 levels on it writes past the runtime's
// 1024-byte buffer, and the runtime's assert then aborts the process. Here the scanner writes
// into a larger scratch buffer; a state that does not fit keeps the levels that do and is
// reported, so the parse it belongs to is refused, not trusted.

#include <stdint.h>
#include <string.h>

#include "parser.h"

enum { HEADER = 10, LEVEL = 4 };

// The scanner checks the size before each level, so it writes at most one level past the buffer;
// twice the buffer leaves room to spare.
#define SCRATCH (2 * TREE_SITTER_SERIALIZATION_BUFFER_SIZE)

static unsigned (*scanner_serialize)(void *, char *);
static TSLanguage bounded;
static _Thread_local int truncated;

static unsigned serialize(void *payload, char *buffer) {
    // The scanner stores int16_t values through this buffer.
    _Alignas(int16_t) char scratch[SCRATCH];
    unsigned length = scanner_serialize(payload, scratch);
    if (length > TREE_SITTER_SERIALIZATION_BUFFER_SIZE) {
        truncated = 1;
        length = HEADER + (TREE_SITTER_SERIALIZATION_BUFFER_SIZE - HEADER) / LEVEL * LEVEL;
    }
    memcpy(buffer, scratch, length);
    return length;
}

// Called once with tree-sitter-yaml's language, before any parse (a OnceLock on the Rust side).
const TSLanguage *rotter_yaml_language(const TSLanguage *yaml) {
    bounded = *yaml;
    scanner_serialize = bounded.external_scanner.serialize;
    bounded.external_scanner.serialize = serialize;
    return &bounded;
}

// Whether a state was cut on this thread since the last call; clears it.
int rotter_yaml_take_truncated(void) {
    int was = truncated;
    truncated = 0;
    return was;
}
