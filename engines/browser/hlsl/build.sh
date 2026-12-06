#!/bin/sh
set -e
here=$(cd "$(dirname "$0")" && pwd)
src=${HLSLPARSER:-$here/../../../third_party/projectm/vendor/hlslparser/src}
llvm=${LLVM:-$(brew --prefix llvm)}
sysroot=${WASI_SYSROOT:-$(brew --prefix wasi-libc)/share/wasi-sysroot}
runtimes=${WASI_RUNTIMES:-$(brew --prefix wasi-runtimes)/share/wasi-sysroot}
builtins=${WASI_BUILTINS:-$(brew --prefix wasi-runtimes)/share/wasi-runtimes/lib/wasm32-unknown-wasip1/libclang_rt.builtins.a}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
printf '#define Log_Error Log_Error_unused\n#define Log_ErrorArgList Log_ErrorArgList_unused\n#include "%s/Engine.cpp"\n' "$src" > "$work/engine-unit.cpp"
"$llvm/bin/clang++" --target=wasm32-wasip1 --sysroot="$sysroot" -std=c++17 -Os -fno-exceptions -Wno-deprecated-declarations \
  '-Dthrow=abort(),(void)' -mexec-model=reactor -nodefaultlibs -isystem "$runtimes/include/wasm32-wasip1/c++/v1" -L"$runtimes/lib/wasm32-wasip1" -I"$src" \
  -Wl,--export=hlsl_preprocess,--export=hlsl_generate,--export=hlsl_errors,--export=hlsl_alloc,--export=hlsl_free,--strip-all \
  -o "$here/hlslparser.wasm" "$here/convert.cpp" "$work/engine-unit.cpp" "$src/CodeWriter.cpp" "$src/GLSLGenerator.cpp" \
  "$src/HLSLParser.cpp" "$src/HLSLTokenizer.cpp" "$src/HLSLTree.cpp" -lc++ -lc++abi -lc "$builtins"
