#include "GLSLGenerator.h"
#include "HLSLParser.h"

#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>

static std::string output;
static std::string errors;

namespace M4 {

void Log_ErrorArgList(const char *format, va_list args) {
    char buffer[1024];
    vsnprintf(buffer, sizeof(buffer), format, args);
    if (!errors.empty())
        errors += '\n';
    errors += buffer;
}

void Log_Error(const char *format, ...) {
    va_list args;
    va_start(args, format);
    Log_ErrorArgList(format, args);
    va_end(args);
}

}

extern "C" {

const char *hlsl_preprocess(const char *source) {
    errors.clear();
    M4::Allocator allocator;
    M4::HLSLTree tree(&allocator);
    M4::HLSLParser parser(&allocator, &tree);
    output.clear();
    if (!parser.ApplyPreprocessor("", source, strlen(source), output))
        return nullptr;
    return output.c_str();
}

const char *hlsl_generate(const char *source, const char *entry) {
    errors.clear();
    M4::Allocator allocator;
    M4::HLSLTree tree(&allocator);
    M4::HLSLParser parser(&allocator, &tree);
    if (!parser.Parse("", source, strlen(source)))
        return nullptr;
    M4::GLSLGenerator generator;
    if (!generator.Generate(&tree, M4::GLSLGenerator::Target_FragmentShader, M4::GLSLGenerator::Version_300_ES, entry,
                            M4::GLSLGenerator::Options(M4::GLSLGenerator::Flag_AlternateNanPropagation)))
        return nullptr;
    output = generator.GetResult();
    return output.c_str();
}

const char *hlsl_errors() {
    return errors.c_str();
}

void *hlsl_alloc(size_t size) {
    return malloc(size);
}

void hlsl_free(void *p) {
    free(p);
}

}

#ifdef HLSL_CLI
int main(int argc, char **argv) {
    std::string source;
    char chunk[4096];
    size_t n;
    while ((n = fread(chunk, 1, sizeof(chunk), stdin)) > 0)
        source.append(chunk, n);
    bool preprocess = argc > 1 && std::string(argv[1]) == "-E";
    const char *result = preprocess ? hlsl_preprocess(source.c_str()) : hlsl_generate(source.c_str(), argc > 1 ? argv[1] : "PS");
    if (!result) {
        fprintf(stderr, "%s\n", hlsl_errors());
        return 1;
    }
    fputs(result, stdout);
    return 0;
}
#endif
