#include <curl/curl.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

enum { TIMEOUT_S = 20, MAX_BODY = 32 * 1024 * 1024 };
typedef struct { unsigned char *data; size_t len; size_t cap; } Body;

static pthread_once_t curl_once = PTHREAD_ONCE_INIT;
static void init_curl(void) { curl_global_init(CURL_GLOBAL_DEFAULT); }

static size_t collect(void *data, size_t size, size_t n, void *user) {
    Body *b = user;
    size_t add = size * n;
    if (add > MAX_BODY - b->len) return 0;
    size_t need = b->len + add;
    size_t want = need + 1;
    if (want > b->cap) {
        size_t cap = b->cap ? b->cap : 4096;
        while (cap < want) {
            if (cap >= MAX_BODY) { cap = MAX_BODY + 1; break; }
            cap *= 2;
            if (cap > MAX_BODY + 1) { cap = MAX_BODY + 1; break; }
        }
        unsigned char *grown = realloc(b->data, cap);
        if (!grown) return 0;
        b->data = grown;
        b->cap = cap;
    }
    memcpy(b->data + b->len, data, add);
    b->len = need;
    b->data[b->len] = '\0';
    return add;
}

long lumen_http_request(const char *url, const char *key, const char *post_json, unsigned char **data, size_t *len) {
    pthread_once(&curl_once, init_curl);
    Body body = {NULL, 0, 0};
    CURL *c = curl_easy_init();
    if (!c) return -1;
    struct curl_slist *headers = NULL;
    if (key) {
        char key_header[256];
        snprintf(key_header, sizeof key_header, "x-api-key: %s", key);
        headers = curl_slist_append(headers, key_header);
    }
    if (post_json) {
        headers = curl_slist_append(headers, "content-type: application/json");
        curl_easy_setopt(c, CURLOPT_POSTFIELDS, post_json);
    }
    if (headers) curl_easy_setopt(c, CURLOPT_HTTPHEADER, headers);
    curl_easy_setopt(c, CURLOPT_URL, url);
    curl_easy_setopt(c, CURLOPT_FOLLOWLOCATION, key ? 0L : 1L);
    curl_easy_setopt(c, CURLOPT_TIMEOUT, (long)TIMEOUT_S);
    curl_easy_setopt(c, CURLOPT_NOSIGNAL, 1L);
    curl_easy_setopt(c, CURLOPT_USERAGENT, "Lumen");
    curl_easy_setopt(c, CURLOPT_WRITEFUNCTION, collect);
    curl_easy_setopt(c, CURLOPT_WRITEDATA, &body);
    long status = -1;
    if (curl_easy_perform(c) == CURLE_OK) curl_easy_getinfo(c, CURLINFO_RESPONSE_CODE, &status);
    curl_easy_cleanup(c);
    curl_slist_free_all(headers);
    if (status != 200) { free(body.data); body.data = NULL; body.len = 0; }
    *data = body.data;
    *len = body.len;
    return status;
}

long lumen_http_get(const char *url, unsigned char **data, size_t *len) { return lumen_http_request(url, NULL, NULL, data, len); }

void lumen_http_free(unsigned char *data) { free(data); }
