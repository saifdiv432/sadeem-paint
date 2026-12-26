/*
 * Multi-tensor cached dynamic ONNX Runtime C-API bridge for Sadeem Paint.
 * Dynamically loads libonnxruntime.so.1 once with RTLD_NODELETE so C++ protobuf/abseil
 * singletons stay valid for the lifetime of the process, and caches up to 4 OrtSessions
 * by model path for instant tiled upscaling and interactive MobileSAM clicking.
 */

#define _GNU_SOURCE
#include <dlfcn.h>
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <onnxruntime_c_api.h>

typedef const OrtApiBase* (*OrtGetApiBaseFn)(void);

typedef struct {
    const char *name;      /* NULL -> resolve by input index */
    const float *data;
    const int64_t *dims;
    size_t ndims;
    size_t elem_count;
} SadeemOrtTensorIn;

typedef struct {
    float *data;           /* malloc()'d by bridge; caller frees via sadeem_ort_free() */
    int64_t dims[8];
    size_t ndims;
    size_t elem_count;
} SadeemOrtTensorOut;

#define SESSION_CACHE_CAP 1

typedef struct {
    char *path;
    OrtSession *session;
    uint64_t last_used;
} CachedSession;

static pthread_mutex_t g_ort_mutex = PTHREAD_MUTEX_INITIALIZER;
static const OrtApi *g_ort_api = NULL;
static int g_ort_probed = 0;
static OrtEnv *g_ort_env = NULL;
static CachedSession g_cache[SESSION_CACHE_CAP];
static uint64_t g_use_counter = 1;

static void set_err(char *err_buf, size_t err_cap, const char *msg) {
    if (err_buf && err_cap > 0) {
        snprintf(err_buf, err_cap, "%s", msg ? msg : "Unknown ONNX Runtime error");
    }
}

static int check_status(const OrtApi *api, OrtStatus *st, char *err_buf, size_t err_cap) {
    if (!st) return 0;
    const char *msg = api->GetErrorMessage(st);
    set_err(err_buf, err_cap, msg);
    api->ReleaseStatus(st);
    return -1;
}

static void ignore_status(const OrtApi *api, OrtStatus *st) {
    if (st) api->ReleaseStatus(st);
}

static const OrtApi *load_ort_api_locked(char *err_buf, size_t err_cap) {
    if (g_ort_probed) {
        if (!g_ort_api) {
            set_err(err_buf, err_cap, "libonnxruntime.so.1 not found (install package: onnxruntime)");
        }
        return g_ort_api;
    }
    g_ort_probed = 1;

    int flags = RTLD_LAZY | RTLD_LOCAL | RTLD_NODELETE;
    void *lib = dlopen("libonnxruntime.so.1", flags);
    if (!lib) lib = dlopen("libonnxruntime.so", flags);
    if (!lib) {
        set_err(err_buf, err_cap, "libonnxruntime.so.1 not found (install package: onnxruntime)");
        return NULL;
    }

    OrtGetApiBaseFn get_base = (OrtGetApiBaseFn)dlsym(lib, "OrtGetApiBase");
    if (!get_base) {
        set_err(err_buf, err_cap, "OrtGetApiBase symbol missing in libonnxruntime");
        return NULL;
    }

    const OrtApiBase *base = get_base();
    if (!base) {
        set_err(err_buf, err_cap, "OrtGetApiBase returned NULL");
        return NULL;
    }

    const OrtApi *api = base->GetApi(ORT_API_VERSION);
    if (!api) {
        api = base->GetApi(17);
    }
    if (!api) {
        set_err(err_buf, err_cap, "Incompatible ONNX Runtime C API version");
        return NULL;
    }
    g_ort_api = api;
    return g_ort_api;
}

static OrtSession *get_or_create_session_locked(
    const OrtApi *api,
    const char *model_path,
    char *err_buf,
    size_t err_cap
) {
    if (!g_ort_env) {
        if (check_status(api, api->CreateEnv(ORT_LOGGING_LEVEL_ERROR, "sadeem-paint", &g_ort_env), err_buf, err_cap)) {
            return NULL;
        }
    }

    /* Check LRU cache */
    int empty_slot = -1;
    int oldest_slot = 0;
    uint64_t oldest_tick = UINT64_MAX;
    for (int i = 0; i < SESSION_CACHE_CAP; i++) {
        if (g_cache[i].session && g_cache[i].path && strcmp(g_cache[i].path, model_path) == 0) {
            g_cache[i].last_used = ++g_use_counter;
            return g_cache[i].session;
        }
        if (!g_cache[i].session && empty_slot < 0) {
            empty_slot = i;
        }
        if (g_cache[i].session && g_cache[i].last_used < oldest_tick) {
            oldest_tick = g_cache[i].last_used;
            oldest_slot = i;
        }
    }

    OrtSessionOptions *opts = NULL;
    OrtSession *sess = NULL;
    if (check_status(api, api->CreateSessionOptions(&opts), err_buf, err_cap)) {
        return NULL;
    }
    ignore_status(api, api->SetIntraOpNumThreads(opts, 4));
    ignore_status(api, api->SetInterOpNumThreads(opts, 1));
    ignore_status(api, api->DisableCpuMemArena(opts));
    ignore_status(api, api->SetSessionGraphOptimizationLevel(opts, ORT_ENABLE_BASIC));

    if (check_status(api, api->CreateSession(g_ort_env, model_path, opts, &sess), err_buf, err_cap)) {
        api->ReleaseSessionOptions(opts);
        return NULL;
    }
    api->ReleaseSessionOptions(opts);

    int slot = (empty_slot >= 0) ? empty_slot : oldest_slot;
    if (g_cache[slot].session) {
        api->ReleaseSession(g_cache[slot].session);
        free(g_cache[slot].path);
        g_cache[slot].session = NULL;
        g_cache[slot].path = NULL;
    }
    g_cache[slot].path = strdup(model_path);
    g_cache[slot].session = sess;
    g_cache[slot].last_used = ++g_use_counter;
    return sess;
}

int sadeem_ort_is_available(void) {
    pthread_mutex_lock(&g_ort_mutex);
    int ok = load_ort_api_locked(NULL, 0) != NULL ? 1 : 0;
    pthread_mutex_unlock(&g_ort_mutex);
    return ok;
}

void sadeem_ort_free(void *ptr) {
    free(ptr);
}

int sadeem_ort_run_multi(
    const char *model_path,
    const SadeemOrtTensorIn *inputs,
    size_t num_inputs,
    SadeemOrtTensorOut *outputs,
    size_t num_outputs,
    char *err_buf,
    size_t err_cap
) {
    if (!model_path || !inputs || num_inputs == 0 || !outputs || num_outputs == 0 ||
        num_inputs > 12 || num_outputs > 8) {
        set_err(err_buf, err_cap, "Invalid arguments to ONNX Runtime bridge");
        return -1;
    }

    for (size_t i = 0; i < num_outputs; i++) {
        memset(&outputs[i], 0, sizeof(SadeemOrtTensorOut));
    }

    pthread_mutex_lock(&g_ort_mutex);

    const OrtApi *api = load_ort_api_locked(err_buf, err_cap);
    if (!api) {
        pthread_mutex_unlock(&g_ort_mutex);
        return -2;
    }

    int rc = -1;
    OrtAllocator *allocator = NULL;
    OrtMemoryInfo *mem_info = NULL;
    char *owned_in_names[12] = {0};
    const char *in_names[12] = {0};
    char *owned_out_names[8] = {0};
    const char *out_names[8] = {0};
    OrtValue *in_tensors[12] = {0};
    OrtValue *out_tensors[8] = {0};

    OrtSession *session = get_or_create_session_locked(api, model_path, err_buf, err_cap);
    if (!session) goto cleanup;

    if (check_status(api, api->GetAllocatorWithDefaultOptions(&allocator), err_buf, err_cap)) goto cleanup;
    if (check_status(api, api->CreateCpuMemoryInfo(OrtArenaAllocator, OrtMemTypeDefault, &mem_info), err_buf, err_cap)) goto cleanup;

    for (size_t i = 0; i < num_inputs; i++) {
        if (inputs[i].name && inputs[i].name[0]) {
            in_names[i] = inputs[i].name;
        } else {
            if (check_status(api, api->SessionGetInputName(session, i, allocator, &owned_in_names[i]), err_buf, err_cap)) goto cleanup;
            in_names[i] = owned_in_names[i];
        }
        size_t nbytes = inputs[i].elem_count * sizeof(float);
        if (check_status(
            api,
            api->CreateTensorWithDataAsOrtValue(
                mem_info,
                (void *)inputs[i].data,
                nbytes,
                inputs[i].dims,
                inputs[i].ndims,
                ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT,
                &in_tensors[i]
            ),
            err_buf,
            err_cap
        )) goto cleanup;
    }

    for (size_t i = 0; i < num_outputs; i++) {
        if (check_status(api, api->SessionGetOutputName(session, i, allocator, &owned_out_names[i]), err_buf, err_cap)) goto cleanup;
        out_names[i] = owned_out_names[i];
    }

    if (check_status(
        api,
        api->Run(
            session,
            NULL,
            in_names,
            (const OrtValue *const *)in_tensors,
            num_inputs,
            out_names,
            num_outputs,
            out_tensors
        ),
        err_buf,
        err_cap
    )) goto cleanup;

    for (size_t i = 0; i < num_outputs; i++) {
        if (!out_tensors[i]) {
            set_err(err_buf, err_cap, "ONNX Runtime returned null output tensor");
            goto cleanup;
        }
        OrtTensorTypeAndShapeInfo *info = NULL;
        if (check_status(api, api->GetTensorTypeAndShape(out_tensors[i], &info), err_buf, err_cap)) goto cleanup;
        size_t nd = 0;
        size_t cnt = 0;
        if (check_status(api, api->GetDimensionsCount(info, &nd), err_buf, err_cap)) {
            api->ReleaseTensorTypeAndShapeInfo(info);
            goto cleanup;
        }
        if (nd > 8) nd = 8;
        if (check_status(api, api->GetDimensions(info, outputs[i].dims, nd), err_buf, err_cap)) {
            api->ReleaseTensorTypeAndShapeInfo(info);
            goto cleanup;
        }
        if (check_status(api, api->GetTensorShapeElementCount(info, &cnt), err_buf, err_cap)) {
            api->ReleaseTensorTypeAndShapeInfo(info);
            goto cleanup;
        }
        api->ReleaseTensorTypeAndShapeInfo(info);

        float *raw = NULL;
        if (check_status(api, api->GetTensorMutableData(out_tensors[i], (void **)&raw), err_buf, err_cap)) goto cleanup;

        float *copy = (float *)malloc(cnt * sizeof(float));
        if (!copy) {
            set_err(err_buf, err_cap, "Out of memory allocating ONNX output tensor");
            goto cleanup;
        }
        memcpy(copy, raw, cnt * sizeof(float));
        outputs[i].data = copy;
        outputs[i].ndims = nd;
        outputs[i].elem_count = cnt;
    }

    rc = 0;

cleanup:
    if (rc != 0) {
        for (size_t i = 0; i < num_outputs; i++) {
            free(outputs[i].data);
            outputs[i].data = NULL;
        }
    }
    for (size_t i = 0; i < num_outputs; i++) {
        if (out_tensors[i]) api->ReleaseValue(out_tensors[i]);
        if (owned_out_names[i] && allocator) ignore_status(api, api->AllocatorFree(allocator, owned_out_names[i]));
    }
    for (size_t i = 0; i < num_inputs; i++) {
        if (in_tensors[i]) api->ReleaseValue(in_tensors[i]);
        if (owned_in_names[i] && allocator) ignore_status(api, api->AllocatorFree(allocator, owned_in_names[i]));
    }
    if (mem_info) api->ReleaseMemoryInfo(mem_info);
    pthread_mutex_unlock(&g_ort_mutex);
    return rc;
}
