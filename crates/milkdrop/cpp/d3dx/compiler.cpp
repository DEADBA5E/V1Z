#include "compiler.h"

#include <d3dx9.h>

#include <chrono>
#include <condition_variable>
#include <cstring>
#include <map>
#include <memory>
#include <mutex>
#include <string>
#ifdef __linux__
#include <sys/resource.h>
#endif

extern "C" HRESULT WINAPI d3dx_compile_shader(const char *source, UINT length, const D3DXMACRO *defines, ID3DXInclude *include, const char *entry,
                                              const char *profile, DWORD flags, ID3DXBuffer **shader, ID3DXBuffer **errors, ID3DXConstantTable **table);

static bool background, pending;
static unsigned abandoned;
static std::chrono::duration<double> patience(0);

#ifdef __wasm__
static HRESULT compile(const std::string &source, const char *entry, const char *profile, ID3DXBuffer **shader, ID3DXBuffer **errors,
                       ID3DXConstantTable **table) {
    return d3dx_compile_shader(source.data(), UINT(source.size()), nullptr, nullptr, entry, profile, 0, shader, errors, table);
}
#else
extern "C" void md_spawn(void (*run)(void *), void *arg);

using Clock = std::chrono::steady_clock;
static constexpr char tooSlow[] = "Compiling takes too long.";

struct Job {
    std::string source, entry, profile;
    Clock::time_point deadline = Clock::now() + std::chrono::duration_cast<Clock::duration>(patience);
    bool done = false, late = false;
    HRESULT result = E_FAIL;
    ID3DXBuffer *shader = nullptr, *errors = nullptr;
    ID3DXConstantTable *table = nullptr;

    ~Job() {
        for (IUnknown *out : {static_cast<IUnknown *>(shader), static_cast<IUnknown *>(errors), static_cast<IUnknown *>(table)})
            if (out)
                out->Release();
    }
};

struct Compiler {
    std::mutex lock;
    std::condition_variable finished;
    std::map<std::string, std::shared_ptr<Job>> jobs;
};

// ! Never destroyed: an abandoned compile can outlive main.
static Compiler &compiler = *new Compiler;

static void run(void *arg) {
#ifdef __linux__
    setpriority(PRIO_PROCESS, 0, 10);
#endif
    std::unique_ptr<std::shared_ptr<Job>> owned(static_cast<std::shared_ptr<Job> *>(arg));
    Job &job = **owned;
    HRESULT result = d3dx_compile_shader(job.source.data(), UINT(job.source.size()), nullptr, nullptr, job.entry.c_str(), job.profile.c_str(), 0, &job.shader,
                                         &job.errors, &job.table);
    std::lock_guard<std::mutex> hold(compiler.lock);
    job.result = result;
    job.done = true;
    compiler.finished.notify_all();
}

static std::shared_ptr<Job> start(const std::string &key, const std::string &source, const char *entry, const char *profile) {
    for (auto it = compiler.jobs.begin(); it != compiler.jobs.end();)
        it = it->second->done && !it->second->late ? compiler.jobs.erase(it) : std::next(it);
    auto job = std::make_shared<Job>();
    job->source = source;
    job->entry = entry;
    job->profile = profile;
    compiler.jobs[key] = job;
    md_spawn(run, new std::shared_ptr<Job>(job));
    return job;
}

template <typename T> static void give(T *from, T **to) {
    if (to && from) {
        from->AddRef();
        *to = from;
    }
}

static HRESULT compile(const std::string &source, const char *entry, const char *profile, ID3DXBuffer **shader, ID3DXBuffer **errors,
                       ID3DXConstantTable **table) {
    // ! ps_2_a and its ps_2_b retry compile to the same code, so they share a job.
    std::string key = std::string(1, profile[0]) + entry + '\n' + source;
    std::unique_lock<std::mutex> hold(compiler.lock);
    auto found = compiler.jobs.find(key);
    std::shared_ptr<Job> job = found == compiler.jobs.end() ? start(key, source, entry, profile) : found->second;
    auto done = [&] { return job->done; };
    if (patience.count() <= 0)
        compiler.finished.wait(hold, done);
    else if (!background)
        compiler.finished.wait_until(hold, job->deadline, done);
    if (!job->done) {
        if (Clock::now() < job->deadline) {
            pending = true;
            return E_FAIL;
        }
        abandoned += !job->late;
        job->late = true;
        if (errors && SUCCEEDED(D3DXCreateBuffer(sizeof tooSlow, errors)))
            memcpy((*errors)->GetBufferPointer(), tooSlow, sizeof tooSlow);
        return E_FAIL;
    }
    give(job->shader, shader);
    give(job->errors, errors);
    give(job->table, table);
    return job->result;
}
#endif

void compiler_background(bool on) {
    background = on;
    if (on)
        pending = false;
}

void compiler_patience(double seconds) {
    patience = std::chrono::duration<double>(seconds);
}

bool compiler_pending() {
    return pending;
}

unsigned compiler_abandoned() {
    return abandoned;
}

HRESULT WINAPI D3DXCompileShader(const char *source, UINT length, const D3DXMACRO *, ID3DXInclude *, const char *entry, const char *profile, DWORD,
                                 ID3DXBuffer **shader, ID3DXBuffer **errors, ID3DXConstantTable **table) {
    for (IUnknown **out : {reinterpret_cast<IUnknown **>(shader), reinterpret_cast<IUnknown **>(errors), reinterpret_cast<IUnknown **>(table)})
        if (out)
            *out = nullptr;
    pending = false;
    return compile(std::string(source, length), entry, profile, shader, errors, table);
}
