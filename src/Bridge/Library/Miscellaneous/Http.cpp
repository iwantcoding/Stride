#include <Stride/Bridge/Library/Library.hpp>
#include <Stride/Bridge/Hooks/HookManager.hpp>
#include <Stride/Client/Scheduling/Registration.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>

#include <Winux/Winux.h>

#include <algorithm>
#include <array>
#include <atomic>
#include <cctype>
#include <cstddef>
#include <cstdint>
#include <exception>
#include <memory>
#include <mutex>
#include <optional>
#include <stdexcept>
#include <string>
#include <string_view>
#include <unordered_map>
#include <utility>
#include <vector>

namespace Stride::Bridge::Library {
namespace {

constexpr std::string_view kExecutorName = "Stride";
constexpr std::string_view kExecutorVersion = "0.1.0";
constexpr char kPendingRequestsRegistryKey[] = "__stride_pending_http_requests";

struct PendingRequest
{
    std::uintptr_t libBase = 0;
    std::uintptr_t scriptContext = 0;
    void* thread = nullptr;
    int registryReference = 0;
    bool returnsBody = false;
    std::string operation;
    std::mutex mutex;
    std::optional<Winux::NetworkResponse> response;
    std::string error;
};

std::mutex gPendingRequestsMutex;
std::unordered_map<void*, std::shared_ptr<PendingRequest>> gPendingRequests;
std::atomic<int> gNextRequestReference{1};

struct NetworkExecutors
{
    Winux::Core::Threading::BackgroundExecutor requests{2};
    Winux::Core::Threading::BackgroundExecutor waiters{2};
};

NetworkExecutors& GetNetworkExecutors()
{
    static NetworkExecutors executors;
    return executors;
}

int ReturnFailure(std::uintptr_t libBase, void* L, const std::string& message)
{
    Client::Runtime::PushNil(libBase, L);
    Client::Runtime::PushLString(libBase, L, message.data(), message.size());
    return 2;
}

bool ReadStringField(
    std::uintptr_t libBase,
    void* L,
    int tableIndex,
    const char* field,
    bool required,
    std::string& value,
    std::string& error)
{
    const int type = Client::Runtime::GetField(libBase, L, tableIndex, field);
    if (type == Client::Runtime::kTypeNil)
    {
        Client::Runtime::Pop(L, 1);
        if (required)
        {
            error = std::string("request: missing required string field '") + field + "'";
            return false;
        }
        value.clear();
        return true;
    }

    if (type != Client::Runtime::kTypeString)
    {
        Client::Runtime::Pop(L, 1);
        error = std::string("request: field '") + field + "' must be a string";
        return false;
    }

    std::size_t length = 0;
    const char* text = Client::Runtime::ToLString(libBase, L, -1, &length);
    if (text == nullptr)
    {
        Client::Runtime::Pop(L, 1);
        error = std::string("request: could not read field '") + field + "'";
        return false;
    }

    value.assign(text, length);
    Client::Runtime::Pop(L, 1);
    return true;
}

bool ReadStringDictionary(
    std::uintptr_t libBase,
    void* L,
    int optionsIndex,
    const char* field,
    Winux::Network::HeaderList& headers,
    std::string& error)
{
    const int type = Client::Runtime::GetField(libBase, L, optionsIndex, field);
    if (type == Client::Runtime::kTypeNil)
    {
        Client::Runtime::Pop(L, 1);
        return true;
    }

    if (type != Client::Runtime::kTypeTable)
    {
        Client::Runtime::Pop(L, 1);
        error = std::string("request: field '") + field + "' must be a table";
        return false;
    }

    const int dictionaryIndex = Client::Runtime::GetTop(L);
    Client::Runtime::PushNil(libBase, L);
    while (Client::Runtime::Next(libBase, L, dictionaryIndex) != 0)
    {
        std::int32_t keyType = 0;
        std::int32_t valueType = 0;
        if (!Client::Runtime::TryGetValueType(L, -2, keyType) ||
            !Client::Runtime::TryGetValueType(L, -1, valueType) ||
            keyType != Client::Runtime::kTypeString ||
            valueType != Client::Runtime::kTypeString)
        {
            Client::Runtime::Pop(L, 2);
            Client::Runtime::Pop(L, 1);
            error = std::string("request: entries in '") + field +
                "' must have string keys and values";
            return false;
        }

        std::size_t keyLength = 0;
        std::size_t valueLength = 0;
        const char* key = Client::Runtime::ToLString(libBase, L, -2, &keyLength);
        const char* value = Client::Runtime::ToLString(libBase, L, -1, &valueLength);
        if (key == nullptr || value == nullptr || keyLength == 0)
        {
            Client::Runtime::Pop(L, 2);
            Client::Runtime::Pop(L, 1);
            error = std::string("request: invalid string entry in '") + field + "'";
            return false;
        }

        headers.emplace_back(
            std::string(key, keyLength),
            std::string(value, valueLength));
        Client::Runtime::Pop(L, 1);
    }
    Client::Runtime::Pop(L, 1);
    return true;
}

bool IsAllowedMethod(std::string_view method)
{
    constexpr std::array<std::string_view, 7> methods = {
        "GET", "HEAD", "POST", "PUT", "DELETE", "OPTIONS", "PATCH"
    };
    return std::find(methods.begin(), methods.end(), method) != methods.end();
}

bool HasHeader(
    const Winux::Network::HeaderList& headers,
    std::string_view wanted)
{
    return std::any_of(
        headers.begin(),
        headers.end(),
        [wanted](const auto& header)
        {
            return header.first.size() == wanted.size() &&
                std::equal(
                    header.first.begin(),
                    header.first.end(),
                    wanted.begin(),
                    [](unsigned char left, unsigned char right)
                    {
                        return std::tolower(left) == std::tolower(right);
                    });
        });
}

std::string_view GetStatusMessage(long statusCode)
{
    switch (statusCode)
    {
    case 100: return "Continue";
    case 101: return "Switching Protocols";
    case 200: return "OK";
    case 201: return "Created";
    case 202: return "Accepted";
    case 204: return "No Content";
    case 206: return "Partial Content";
    case 300: return "Multiple Choices";
    case 301: return "Moved Permanently";
    case 302: return "Found";
    case 303: return "See Other";
    case 304: return "Not Modified";
    case 307: return "Temporary Redirect";
    case 308: return "Permanent Redirect";
    case 400: return "Bad Request";
    case 401: return "Unauthorized";
    case 403: return "Forbidden";
    case 404: return "Not Found";
    case 405: return "Method Not Allowed";
    case 408: return "Request Timeout";
    case 409: return "Conflict";
    case 410: return "Gone";
    case 413: return "Content Too Large";
    case 414: return "URI Too Long";
    case 415: return "Unsupported Media Type";
    case 418: return "I'm a teapot";
    case 422: return "Unprocessable Content";
    case 425: return "Too Early";
    case 429: return "Too Many Requests";
    case 500: return "Internal Server Error";
    case 501: return "Not Implemented";
    case 502: return "Bad Gateway";
    case 503: return "Service Unavailable";
    case 504: return "Gateway Timeout";
    default: return "Unknown";
    }
}

bool PinRequestThread(
    std::uintptr_t libBase,
    void* L,
    int reference)
{
    int type = Client::Runtime::GetField(
        libBase,
        L,
        Client::Runtime::kRegistryIndex,
        kPendingRequestsRegistryKey);
    if (type == Client::Runtime::kTypeNil)
    {
        Client::Runtime::Pop(L, 1);
        Client::Runtime::CreateTable(libBase, L, 0, 0);
        Client::Runtime::PushValue(libBase, L, -1);
        Client::Runtime::SetField(
            libBase,
            L,
            Client::Runtime::kRegistryIndex,
            kPendingRequestsRegistryKey);
    }
    else if (type != Client::Runtime::kTypeTable)
    {
        Client::Runtime::Pop(L, 1);
        return false;
    }

    const int requestsIndex = Client::Runtime::GetTop(L);
    Client::Runtime::PushThread(libBase, L);
    Client::Runtime::RawSetI(libBase, L, requestsIndex, reference);
    Client::Runtime::Pop(L, 1);
    return true;
}

void UnpinRequestThread(
    std::uintptr_t libBase,
    void* L,
    int reference)
{
    const int type = Client::Runtime::GetField(
        libBase,
        L,
        Client::Runtime::kRegistryIndex,
        kPendingRequestsRegistryKey);
    if (type != Client::Runtime::kTypeTable)
    {
        Client::Runtime::Pop(L, 1);
        return;
    }

    Client::Runtime::PushNil(libBase, L);
    Client::Runtime::RawSetI(libBase, L, -2, reference);
    Client::Runtime::Pop(L, 1);
}

std::shared_ptr<PendingRequest> FindPendingRequest(void* L)
{
    std::lock_guard lock(gPendingRequestsMutex);
    const auto found = gPendingRequests.find(L);
    return found == gPendingRequests.end() ? nullptr : found->second;
}

void ForgetPendingRequest(void* L)
{
    std::lock_guard lock(gPendingRequestsMutex);
    gPendingRequests.erase(L);
}

int PushResponse(
    std::uintptr_t libBase,
    void* L,
    const Winux::NetworkResponse& response)
{
    Client::Runtime::CreateTable(libBase, L, 0, 5);

    Client::Runtime::PushBoolean(
        L,
        response.StatusCode >= 200 && response.StatusCode < 300);
    Client::Runtime::SetField(libBase, L, -2, "Success");

    if (response.Body.empty())
    {
        Client::Runtime::PushLString(libBase, L, "", 0);
    }
    else
    {
        Client::Runtime::PushLString(
            libBase,
            L,
            reinterpret_cast<const char*>(response.Body.data()),
            response.Body.size());
    }
    Client::Runtime::SetField(libBase, L, -2, "Body");

    Client::Runtime::PushNumber(L, static_cast<double>(response.StatusCode));
    Client::Runtime::SetField(libBase, L, -2, "StatusCode");

    const std::string_view statusMessage = GetStatusMessage(response.StatusCode);
    Client::Runtime::PushLString(
        libBase,
        L,
        statusMessage.data(),
        statusMessage.size());
    Client::Runtime::SetField(libBase, L, -2, "StatusMessage");

    Client::Runtime::CreateTable(libBase, L, 0, static_cast<int>(response.Headers.size()));
    for (const auto& [name, value] : response.Headers)
    {
        Client::Runtime::PushLString(libBase, L, value.data(), value.size());
        Client::Runtime::SetField(libBase, L, -2, name.c_str());
    }
    Client::Runtime::SetField(libBase, L, -2, "Headers");
    return 1;
}

int CompletePendingRequest(void* L, std::string_view fallbackOperation)
{
    const auto request = FindPendingRequest(L);
    if (request == nullptr)
    {
        return ReturnFailure(
            GetLibBase(),
            L,
            std::string(fallbackOperation) + ": lost pending request state");
    }

    std::optional<Winux::NetworkResponse> response;
    std::string error;
    {
        std::lock_guard lock(request->mutex);
        response = std::move(request->response);
        error = std::move(request->error);
    }

    UnpinRequestThread(request->libBase, L, request->registryReference);
    ForgetPendingRequest(L);
    if (!error.empty())
    {
        return ReturnFailure(request->libBase, L, request->operation + ": " + error);
    }
    if (!response.has_value())
    {
        return ReturnFailure(
            request->libBase,
            L,
            request->operation + ": completed without a response");
    }
    if (request->returnsBody)
    {
        const auto* const body = response->Body.empty()
            ? ""
            : reinterpret_cast<const char*>(response->Body.data());
        Client::Runtime::PushLString(request->libBase, L, body, response->Body.size());
        return 1;
    }
    return PushResponse(request->libBase, L, *response);
}

void ResumeRequestOnScheduler(void*, void* userData)
{
    auto* const requestPointer = static_cast<PendingRequest*>(userData);
    const auto request = FindPendingRequest(requestPointer->thread);
    if (request == nullptr || request.get() != requestPointer)
    {
        return;
    }

    const int status = Client::Runtime::ResumeThroughScriptContext(
        request->libBase,
        request->scriptContext,
        request->thread,
        0);
    if (status != 0 && status != 1)
    {
        UnpinRequestThread(request->libBase, request->thread, request->registryReference);
        ForgetPendingRequest(request->thread);
    }
}

int RequestContinuation(void* L, int)
{
    return CompletePendingRequest(L, "request");
}

int HttpGetContinuation(void* L, int)
{
    return CompletePendingRequest(L, "game:HttpGet");
}

int StartRequest(
    std::uintptr_t libBase,
    void* L,
    Winux::NetworkRequest networkRequest,
    bool returnsBody,
    std::string_view operation)
{
    if (!HasHeader(networkRequest.Headers, "User-Agent"))
    {
        networkRequest.Headers.emplace_back(
            "User-Agent",
            std::string(kExecutorName) + "/" + std::string(kExecutorVersion));
    }

    std::uintptr_t scriptContext = 0;
    if (!Client::Runtime::TryGetThreadScriptContext(L, scriptContext))
    {
        return ReturnFailure(
            libBase,
            L,
            std::string(operation) + ": could not acquire the current ScriptContext");
    }

    const int reference = gNextRequestReference.fetch_add(1, std::memory_order_relaxed);
    if (reference <= 0)
    {
        return ReturnFailure(libBase, L, std::string(operation) + ": exhausted coroutine references");
    }

    auto request = std::make_shared<PendingRequest>();
    request->libBase = libBase;
    request->scriptContext = scriptContext;
    request->thread = L;
    request->registryReference = reference;
    request->returnsBody = returnsBody;
    request->operation.assign(operation);
    if (!PinRequestThread(libBase, L, reference))
    {
        return ReturnFailure(
            libBase,
            L,
            std::string(operation) + ": could not root the pending coroutine");
    }
    bool inserted = false;
    {
        std::lock_guard lock(gPendingRequestsMutex);
        inserted = gPendingRequests.emplace(L, request).second;
    }
    if (!inserted)
    {
        UnpinRequestThread(libBase, L, reference);
        return ReturnFailure(
            libBase,
            L,
            std::string(operation) + ": this coroutine already has a pending request");
    }

    try
    {
        auto& executors = GetNetworkExecutors();
        auto task = Winux::Get<Winux::Network>().SendAsync(
            std::move(networkRequest),
            executors.requests);
        executors.waiters.SubmitTask(
            [task = std::move(task), request]() mutable
            {
                auto result = task.Get();
                {
                    std::lock_guard lock(request->mutex);
                    if (result.Failed())
                    {
                        request->error = result.Message();
                    }
                    else
                    {
                        request->response = std::move(result).Value();
                    }
                }

                if (!Client::Scheduling::ScheduleOnScheduler(
                        request->libBase,
                        &ResumeRequestOnScheduler,
                        request.get()))
                {
                    std::lock_guard lock(request->mutex);
                    request->error = "failed to queue coroutine resumption";
                }
            });
    }
    catch (const std::exception& exception)
    {
        UnpinRequestThread(libBase, L, reference);
        ForgetPendingRequest(L);
        return ReturnFailure(libBase, L, std::string(operation) + ": " + exception.what());
    }

    return Client::Runtime::Yield(libBase, L, 0);
}

int Request(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::int32_t optionsType = 0;
    if (!Client::Runtime::TryGetValueType(L, 1, optionsType) ||
        optionsType != Client::Runtime::kTypeTable)
    {
        return ReturnFailure(libBase, L, "bad argument #1 to 'request' (table expected)");
    }

    Winux::NetworkRequest networkRequest;
    std::string error;
    if (!ReadStringField(libBase, L, 1, "Url", true, networkRequest.Url, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    if (!ReadStringField(libBase, L, 1, "Method", false, networkRequest.Method, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    if (networkRequest.Method.empty())
    {
        networkRequest.Method = "GET";
    }
    if (!IsAllowedMethod(networkRequest.Method))
    {
        return ReturnFailure(libBase, L, "request: unsupported HTTP method");
    }
    if (!networkRequest.Url.starts_with("http://") &&
        !networkRequest.Url.starts_with("https://"))
    {
        return ReturnFailure(libBase, L, "request: Url must use http or https");
    }

    std::string body;
    if (!ReadStringField(libBase, L, 1, "Body", false, body, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    networkRequest.Body.assign(
        reinterpret_cast<const std::byte*>(body.data()),
        reinterpret_cast<const std::byte*>(body.data() + body.size()));

    if (!ReadStringDictionary(
            libBase,
            L,
            1,
            "Headers",
            networkRequest.Headers,
            error))
    {
        return ReturnFailure(libBase, L, error);
    }

    Winux::Network::HeaderList cookies;
    if (!ReadStringDictionary(libBase, L, 1, "Cookies", cookies, error))
    {
        return ReturnFailure(libBase, L, error);
    }
    if (!cookies.empty())
    {
        std::string cookieHeader;
        for (const auto& [name, value] : cookies)
        {
            if (!cookieHeader.empty())
            {
                cookieHeader += "; ";
            }
            cookieHeader += name;
            cookieHeader += '=';
            cookieHeader += value;
        }
        networkRequest.Headers.emplace_back("Cookie", std::move(cookieHeader));
    }
    return StartRequest(libBase, L, std::move(networkRequest), false, "request");
}

int HandleHttpGet(void* L)
{
    const std::uintptr_t libBase = GetLibBase();
    std::int32_t urlType = 0;
    if (!Client::Runtime::TryGetValueType(L, 2, urlType) ||
        urlType != Client::Runtime::kTypeString)
    {
        return ReturnFailure(libBase, L, "bad argument #1 to 'HttpGet' (string expected)");
    }

    std::size_t urlLength = 0;
    const char* url = Client::Runtime::ToLString(libBase, L, 2, &urlLength);
    if (url == nullptr)
    {
        return ReturnFailure(libBase, L, "game:HttpGet: could not read URL");
    }

    Winux::NetworkRequest networkRequest;
    networkRequest.Url.assign(url, urlLength);
    networkRequest.Method = "GET";
    if (!networkRequest.Url.starts_with("http://") &&
        !networkRequest.Url.starts_with("https://"))
    {
        return ReturnFailure(libBase, L, "game:HttpGet: URL must use http or https");
    }

    return StartRequest(libBase, L, std::move(networkRequest), true, "game:HttpGet");
}

}

void RegisterHttp(Execution::Environment& env)
{
    if (!Hooks::RequestNamecallHook({"HttpGet", &HandleHttpGet, &HttpGetContinuation}))
    {
        throw std::logic_error("could not register the game:HttpGet namecall hook request");
    }

    env.RegisterFunction("request", &Request, &RequestContinuation);
    env.RegisterFunction("http_request", &Request, &RequestContinuation);
}

}
