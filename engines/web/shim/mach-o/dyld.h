#pragma once

#include <cstdint>
#include <cstring>

inline int _NSGetExecutablePath(char *buffer, uint32_t *size) {
    const char path[] = "/md2-web";
    if (*size < sizeof path)
        return -1;
    memcpy(buffer, path, sizeof path);
    return 0;
}
