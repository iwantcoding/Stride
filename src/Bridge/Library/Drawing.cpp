#include <Stride/Bridge/Library/Library.hpp>

#include <Stride/Bridge/Drawing/DrawingStore.hpp>
#include <Stride/Bridge/Execution/Environment.hpp>
#include <Stride/Client/Offsets.hpp>
#include <Stride/Client/Runtime/StateAccess.hpp>
#include <Stride/Diagnostics/Logger.hpp>

#include <algorithm>
#include <cstdint>
#include <cstring>
#include <memory>
#include <string>

namespace Stride::Bridge::Library {

namespace {

constexpr std::uint32_t kDrawingUserdataMagic = 0x53544452u; // "STDR"
constexpr char kDrawingMetatableKey[] = "__stride_drawing_object_mt";
constexpr int kThrowErrorSentinel = -2;

struct DrawingUserdata
{
    std::uint32_t magic = 0;
    Drawing::DrawingType type = Drawing::DrawingType::Line;
    std::uint64_t id = 0;
};

int ThrowError(std::uintptr_t libBase, void* thread, const char* message)
{
    const char* safe = message != nullptr ? message : "Drawing error";
    Client::Runtime::PushLString(libBase, thread, safe, std::strlen(safe));
    return kThrowErrorSentinel;
}

bool TryReadString(
    std::uintptr_t libBase,
    void* thread,
    int index,
    std::string& out)
{
    std::int32_t valueType = 0;
    if (!Client::Runtime::TryGetValueType(thread, index, valueType) ||
        valueType != Client::Offsets::TValue::String)
    {
        return false;
    }

    std::size_t len = 0;
    const char* str = Client::Runtime::ToLString(libBase, thread, index, &len);
    if (str == nullptr)
    {
        return false;
    }
    out.assign(str, len);
    return true;
}

bool TryGetTypeOf(
    std::uintptr_t libBase,
    void* thread,
    int index,
    std::string& outType)
{
    Client::Runtime::GetField(libBase, thread, Client::Runtime::kGlobalsIndex, "typeof");
    std::int32_t fnType = 0;
    if (!Client::Runtime::TryGetValueType(thread, -1, fnType) ||
        fnType != Client::Offsets::TValue::Function)
    {
        Client::Runtime::Pop(thread, 1);
        return false;
    }

    Client::Runtime::PushValue(libBase, thread, index);
    Client::Runtime::Call(libBase, thread, 1, 1);

    const bool ok = TryReadString(libBase, thread, Client::Runtime::GetTop(thread), outType);
    Client::Runtime::Pop(thread, 1);
    return ok;
}

bool TryReadVec2(
    std::uintptr_t libBase,
    void* thread,
    int index,
    Drawing::Vec2& out)
{
    std::string typeName;
    if (!TryGetTypeOf(libBase, thread, index, typeName) || typeName != "Vector2")
    {
        return false;
    }

    Client::Runtime::GetField(libBase, thread, index, "X");
    double x = 0.0;
    const bool hasX = Client::Runtime::TryGetNumber(thread, Client::Runtime::GetTop(thread), x);
    Client::Runtime::Pop(thread, 1);

    Client::Runtime::GetField(libBase, thread, index, "Y");
    double y = 0.0;
    const bool hasY = Client::Runtime::TryGetNumber(thread, Client::Runtime::GetTop(thread), y);
    Client::Runtime::Pop(thread, 1);

    if (!hasX || !hasY)
    {
        return false;
    }

    out.x = static_cast<float>(x);
    out.y = static_cast<float>(y);
    return true;
}

bool TryReadColor3(
    std::uintptr_t libBase,
    void* thread,
    int index,
    Drawing::Color3& out)
{
    std::string typeName;
    if (!TryGetTypeOf(libBase, thread, index, typeName) || typeName != "Color3")
    {
        return false;
    }

    Client::Runtime::GetField(libBase, thread, index, "R");
    double r = 0.0;
    const bool hasR = Client::Runtime::TryGetNumber(thread, Client::Runtime::GetTop(thread), r);
    Client::Runtime::Pop(thread, 1);

    Client::Runtime::GetField(libBase, thread, index, "G");
    double g = 0.0;
    const bool hasG = Client::Runtime::TryGetNumber(thread, Client::Runtime::GetTop(thread), g);
    Client::Runtime::Pop(thread, 1);

    Client::Runtime::GetField(libBase, thread, index, "B");
    double b = 0.0;
    const bool hasB = Client::Runtime::TryGetNumber(thread, Client::Runtime::GetTop(thread), b);
    Client::Runtime::Pop(thread, 1);

    if (!hasR || !hasG || !hasB)
    {
        return false;
    }

    out.r = static_cast<float>(r);
    out.g = static_cast<float>(g);
    out.b = static_cast<float>(b);
    return true;
}

bool PushVec2(std::uintptr_t libBase, void* thread, const Drawing::Vec2& v)
{
    Client::Runtime::GetField(libBase, thread, Client::Runtime::kGlobalsIndex, "Vector2");
    std::int32_t vec2Type = 0;
    if (!Client::Runtime::TryGetValueType(thread, -1, vec2Type) ||
        vec2Type != Client::Offsets::TValue::Table)
    {
        Client::Runtime::Pop(thread, 1);
        return false;
    }

    Client::Runtime::GetField(libBase, thread, -1, "new");
    Client::Runtime::Remove(thread, -2);
    Client::Runtime::PushNumber(thread, static_cast<double>(v.x));
    Client::Runtime::PushNumber(thread, static_cast<double>(v.y));

    Diagnostics::Debug("drawing: PushVec2 calling Vector2.new");
    Client::Runtime::Call(libBase, thread, 2, 1);
    return true;
}

bool PushColor3(std::uintptr_t libBase, void* thread, const Drawing::Color3& c)
{
    Client::Runtime::GetField(libBase, thread, Client::Runtime::kGlobalsIndex, "Color3");
    std::int32_t color3Type = 0;
    if (!Client::Runtime::TryGetValueType(thread, -1, color3Type) ||
        color3Type != Client::Offsets::TValue::Table)
    {
        Client::Runtime::Pop(thread, 1);
        return false;
    }

    Client::Runtime::GetField(libBase, thread, -1, "new");
    Client::Runtime::Remove(thread, -2);
    Client::Runtime::PushNumber(thread, static_cast<double>(c.r));
    Client::Runtime::PushNumber(thread, static_cast<double>(c.g));
    Client::Runtime::PushNumber(thread, static_cast<double>(c.b));

    Diagnostics::Debug("drawing: PushColor3 calling Color3.new");
    Client::Runtime::Call(libBase, thread, 3, 1);
    return true;
}

DrawingUserdata* TryGetDrawingUserdata(std::uintptr_t libBase, void* thread, int index)
{
    std::int32_t valueType = 0;
    if (!Client::Runtime::TryGetValueType(thread, index, valueType) ||
        valueType != Client::Offsets::TValue::Userdata)
    {
        return nullptr;
    }

    void* raw = Client::Runtime::ToUserdata(libBase, thread, index);
    if (raw == nullptr)
    {
        return nullptr;
    }

    auto* ud = static_cast<DrawingUserdata*>(raw);
    if (ud->magic != kDrawingUserdataMagic)
    {
        return nullptr;
    }
    return ud;
}

int DrawingObjectDestroy(void* thread)
{
    const auto libBase = GetLibBase();
    auto* ud = TryGetDrawingUserdata(libBase, thread, 1);
    if (ud != nullptr)
    {
        Drawing::DrawingStore::Instance().DestroyById(ud->id);
    }
    return 0;
}

int PushPropertyValue(
    std::uintptr_t libBase,
    void* thread,
    const DrawingUserdata& ud,
    const std::string& prop)
{
    if (prop == "__OBJECT_EXISTS")
    {
        const auto obj = Drawing::DrawingStore::Instance().FindById(ud.id);
        Client::Runtime::PushBoolean(thread, obj != nullptr);
        return 1;
    }

    if (prop == "Destroy" || prop == "Remove")
    {
        Execution::Environment::PushFunction(
            libBase,
            thread,
            prop.c_str(),
            &DrawingObjectDestroy);
        return 1;
    }

    auto& store = Drawing::DrawingStore::Instance();
    const auto obj = store.FindById(ud.id);
    if (!obj)
    {
        return ThrowError(libBase, thread, "Drawing object no longer exists");
    }

    std::lock_guard<std::mutex> lock(store.Mutex());

    // Common properties
    if (prop == "Visible")
    {
        Client::Runtime::PushBoolean(thread, obj->visible);
        return 1;
    }
    if (prop == "ZIndex")
    {
        Client::Runtime::PushNumber(thread, static_cast<double>(obj->zIndex));
        return 1;
    }
    if (prop == "Transparency")
    {
        Client::Runtime::PushNumber(thread, static_cast<double>(obj->transparency));
        return 1;
    }
    if (prop == "Color")
    {
        if (!PushColor3(libBase, thread, obj->color))
        {
            return ThrowError(libBase, thread, "Failed to construct Color3");
        }
        return 1;
    }

    switch (obj->type)
    {
        case Drawing::DrawingType::Line:
        {
            if (prop == "From")
            {
                return PushVec2(libBase, thread, obj->from) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "To")
            {
                return PushVec2(libBase, thread, obj->to) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "Thickness")
            {
                Client::Runtime::PushNumber(thread, static_cast<double>(obj->thickness));
                return 1;
            }
            break;
        }
        case Drawing::DrawingType::Text:
        {
            if (prop == "Text")
            {
                Client::Runtime::PushLString(libBase, thread, obj->text.data(), obj->text.size());
                return 1;
            }
            if (prop == "Size")
            {
                Client::Runtime::PushNumber(thread, static_cast<double>(obj->textSize));
                return 1;
            }
            if (prop == "Center")
            {
                Client::Runtime::PushBoolean(thread, obj->center);
                return 1;
            }
            if (prop == "Outline")
            {
                Client::Runtime::PushBoolean(thread, obj->outline);
                return 1;
            }
            if (prop == "OutlineColor")
            {
                return PushColor3(libBase, thread, obj->outlineColor) ? 1 : ThrowError(libBase, thread, "Failed to construct Color3");
            }
            if (prop == "Position")
            {
                return PushVec2(libBase, thread, obj->position) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "Font")
            {
                Client::Runtime::PushNumber(thread, static_cast<double>(obj->font));
                return 1;
            }
            if (prop == "TextBounds")
            {
                const auto bounds = store.MeasureTextBounds(obj->text, obj->textSize, obj->font);
                return PushVec2(libBase, thread, bounds) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            break;
        }
        case Drawing::DrawingType::Image:
        {
            if (prop == "Data")
            {
                Client::Runtime::PushLString(
                    libBase,
                    thread,
                    obj->rawImageData.data(),
                    obj->rawImageData.size());
                return 1;
            }
            if (prop == "Size")
            {
                return PushVec2(libBase, thread, obj->size) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "Position")
            {
                return PushVec2(libBase, thread, obj->position) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "Rounding")
            {
                Client::Runtime::PushNumber(thread, static_cast<double>(obj->rounding));
                return 1;
            }
            if (prop == "Uri")
            {
                Client::Runtime::PushLString(libBase, thread, obj->uri.data(), obj->uri.size());
                return 1;
            }
            break;
        }
        case Drawing::DrawingType::Circle:
        {
            if (prop == "Position")
            {
                return PushVec2(libBase, thread, obj->position) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "Radius")
            {
                Client::Runtime::PushNumber(thread, static_cast<double>(obj->radius));
                return 1;
            }
            if (prop == "Thickness")
            {
                Client::Runtime::PushNumber(thread, static_cast<double>(obj->thickness));
                return 1;
            }
            if (prop == "NumSides")
            {
                Client::Runtime::PushNumber(thread, static_cast<double>(obj->numSides));
                return 1;
            }
            if (prop == "Filled")
            {
                Client::Runtime::PushBoolean(thread, obj->filled);
                return 1;
            }
            break;
        }
        case Drawing::DrawingType::Square:
        {
            if (prop == "Position")
            {
                return PushVec2(libBase, thread, obj->position) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "Size")
            {
                return PushVec2(libBase, thread, obj->size) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "Thickness")
            {
                Client::Runtime::PushNumber(thread, static_cast<double>(obj->thickness));
                return 1;
            }
            if (prop == "Filled")
            {
                Client::Runtime::PushBoolean(thread, obj->filled);
                return 1;
            }
            if (prop == "Rounding")
            {
                Client::Runtime::PushNumber(thread, static_cast<double>(obj->rounding));
                return 1;
            }
            break;
        }
        case Drawing::DrawingType::Quad:
        {
            if (prop == "PointA")
            {
                return PushVec2(libBase, thread, obj->pointA) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "PointB")
            {
                return PushVec2(libBase, thread, obj->pointB) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "PointC")
            {
                return PushVec2(libBase, thread, obj->pointC) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "PointD")
            {
                return PushVec2(libBase, thread, obj->pointD) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "Thickness")
            {
                Client::Runtime::PushNumber(thread, static_cast<double>(obj->thickness));
                return 1;
            }
            if (prop == "Filled")
            {
                Client::Runtime::PushBoolean(thread, obj->filled);
                return 1;
            }
            break;
        }
        case Drawing::DrawingType::Triangle:
        {
            if (prop == "PointA")
            {
                return PushVec2(libBase, thread, obj->pointA) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "PointB")
            {
                return PushVec2(libBase, thread, obj->pointB) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "PointC")
            {
                return PushVec2(libBase, thread, obj->pointC) ? 1 : ThrowError(libBase, thread, "Failed to construct Vector2");
            }
            if (prop == "Thickness")
            {
                Client::Runtime::PushNumber(thread, static_cast<double>(obj->thickness));
                return 1;
            }
            if (prop == "Filled")
            {
                Client::Runtime::PushBoolean(thread, obj->filled);
                return 1;
            }
            break;
        }
    }

    return ThrowError(libBase, thread, "Invalid Drawing property");
}

int SetPropertyValue(
    std::uintptr_t libBase,
    void* thread,
    const DrawingUserdata& ud,
    const std::string& prop,
    int valueIndex)
{
    auto& store = Drawing::DrawingStore::Instance();
    const auto obj = store.FindById(ud.id);
    if (!obj)
    {
        return ThrowError(libBase, thread, "Drawing object no longer exists");
    }

    if (prop == "Data" && obj->type == Drawing::DrawingType::Image)
    {
        std::string bytes;
        if (!TryReadString(libBase, thread, valueIndex, bytes))
        {
            return ThrowError(libBase, thread, "Image.Data expects a string");
        }
        store.SetImageData(obj, bytes);
        return 0;
    }

    std::lock_guard<std::mutex> lock(store.Mutex());

    if (prop == "Visible")
    {
        bool val = false;
        if (!Client::Runtime::TryGetBoolean(thread, valueIndex, val))
        {
            return ThrowError(libBase, thread, "Visible expects a boolean");
        }
        obj->visible = val;
        return 0;
    }
    if (prop == "ZIndex")
    {
        double val = 0.0;
        if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
        {
            return ThrowError(libBase, thread, "ZIndex expects a number");
        }
        obj->zIndex = static_cast<int>(val);
        return 0;
    }
    if (prop == "Transparency")
    {
        double val = 1.0;
        if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
        {
            return ThrowError(libBase, thread, "Transparency expects a number");
        }
        obj->transparency = static_cast<float>(std::clamp(val, 0.0, 1.0));
        return 0;
    }
    if (prop == "Color")
    {
        Drawing::Color3 val{};
        if (!TryReadColor3(libBase, thread, valueIndex, val))
        {
            return ThrowError(libBase, thread, "Color expects a Color3");
        }
        obj->color = val;
        return 0;
    }

    switch (obj->type)
    {
        case Drawing::DrawingType::Line:
        {
            if (prop == "From")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->from))
                {
                    return ThrowError(libBase, thread, "From expects a Vector2");
                }
                return 0;
            }
            if (prop == "To")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->to))
                {
                    return ThrowError(libBase, thread, "To expects a Vector2");
                }
                return 0;
            }
            if (prop == "Thickness")
            {
                double val = 1.0;
                if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Thickness expects a number");
                }
                obj->thickness = static_cast<float>(val);
                return 0;
            }
            break;
        }
        case Drawing::DrawingType::Text:
        {
            if (prop == "Text")
            {
                if (!TryReadString(libBase, thread, valueIndex, obj->text))
                {
                    return ThrowError(libBase, thread, "Text expects a string");
                }
                return 0;
            }
            if (prop == "Size")
            {
                double val = 16.0;
                if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Size expects a number");
                }
                obj->textSize = static_cast<float>(val);
                return 0;
            }
            if (prop == "Center")
            {
                bool val = false;
                if (!Client::Runtime::TryGetBoolean(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Center expects a boolean");
                }
                obj->center = val;
                return 0;
            }
            if (prop == "Outline")
            {
                bool val = false;
                if (!Client::Runtime::TryGetBoolean(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Outline expects a boolean");
                }
                obj->outline = val;
                return 0;
            }
            if (prop == "OutlineColor")
            {
                if (!TryReadColor3(libBase, thread, valueIndex, obj->outlineColor))
                {
                    return ThrowError(libBase, thread, "OutlineColor expects a Color3");
                }
                return 0;
            }
            if (prop == "Position")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->position))
                {
                    return ThrowError(libBase, thread, "Position expects a Vector2");
                }
                return 0;
            }
            if (prop == "Font")
            {
                double val = 0.0;
                if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Font expects a number");
                }
                obj->font = static_cast<int>(val);
                return 0;
            }
            break;
        }
        case Drawing::DrawingType::Image:
        {
            if (prop == "Size")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->size))
                {
                    return ThrowError(libBase, thread, "Size expects a Vector2");
                }
                return 0;
            }
            if (prop == "Position")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->position))
                {
                    return ThrowError(libBase, thread, "Position expects a Vector2");
                }
                return 0;
            }
            if (prop == "Rounding")
            {
                double val = 0.0;
                if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Rounding expects a number");
                }
                obj->rounding = static_cast<float>(val);
                return 0;
            }
            if (prop == "Uri")
            {
                if (!TryReadString(libBase, thread, valueIndex, obj->uri))
                {
                    return ThrowError(libBase, thread, "Uri expects a string");
                }
                return 0;
            }
            break;
        }
        case Drawing::DrawingType::Circle:
        {
            if (prop == "Position")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->position))
                {
                    return ThrowError(libBase, thread, "Position expects a Vector2");
                }
                return 0;
            }
            if (prop == "Radius")
            {
                double val = 0.0;
                if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Radius expects a number");
                }
                obj->radius = static_cast<float>(val);
                return 0;
            }
            if (prop == "Thickness")
            {
                double val = 1.0;
                if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Thickness expects a number");
                }
                obj->thickness = static_cast<float>(val);
                return 0;
            }
            if (prop == "NumSides")
            {
                double val = 64.0;
                if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "NumSides expects a number");
                }
                obj->numSides = static_cast<int>(val);
                return 0;
            }
            if (prop == "Filled")
            {
                bool val = false;
                if (!Client::Runtime::TryGetBoolean(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Filled expects a boolean");
                }
                obj->filled = val;
                return 0;
            }
            break;
        }
        case Drawing::DrawingType::Square:
        {
            if (prop == "Position")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->position))
                {
                    return ThrowError(libBase, thread, "Position expects a Vector2");
                }
                return 0;
            }
            if (prop == "Size")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->size))
                {
                    return ThrowError(libBase, thread, "Size expects a Vector2");
                }
                return 0;
            }
            if (prop == "Thickness")
            {
                double val = 1.0;
                if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Thickness expects a number");
                }
                obj->thickness = static_cast<float>(val);
                return 0;
            }
            if (prop == "Filled")
            {
                bool val = false;
                if (!Client::Runtime::TryGetBoolean(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Filled expects a boolean");
                }
                obj->filled = val;
                return 0;
            }
            if (prop == "Rounding")
            {
                double val = 0.0;
                if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Rounding expects a number");
                }
                obj->rounding = static_cast<float>(val);
                return 0;
            }
            break;
        }
        case Drawing::DrawingType::Quad:
        {
            if (prop == "PointA")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->pointA))
                {
                    return ThrowError(libBase, thread, "PointA expects a Vector2");
                }
                return 0;
            }
            if (prop == "PointB")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->pointB))
                {
                    return ThrowError(libBase, thread, "PointB expects a Vector2");
                }
                return 0;
            }
            if (prop == "PointC")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->pointC))
                {
                    return ThrowError(libBase, thread, "PointC expects a Vector2");
                }
                return 0;
            }
            if (prop == "PointD")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->pointD))
                {
                    return ThrowError(libBase, thread, "PointD expects a Vector2");
                }
                return 0;
            }
            if (prop == "Thickness")
            {
                double val = 1.0;
                if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Thickness expects a number");
                }
                obj->thickness = static_cast<float>(val);
                return 0;
            }
            if (prop == "Filled")
            {
                bool val = false;
                if (!Client::Runtime::TryGetBoolean(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Filled expects a boolean");
                }
                obj->filled = val;
                return 0;
            }
            break;
        }
        case Drawing::DrawingType::Triangle:
        {
            if (prop == "PointA")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->pointA))
                {
                    return ThrowError(libBase, thread, "PointA expects a Vector2");
                }
                return 0;
            }
            if (prop == "PointB")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->pointB))
                {
                    return ThrowError(libBase, thread, "PointB expects a Vector2");
                }
                return 0;
            }
            if (prop == "PointC")
            {
                if (!TryReadVec2(libBase, thread, valueIndex, obj->pointC))
                {
                    return ThrowError(libBase, thread, "PointC expects a Vector2");
                }
                return 0;
            }
            if (prop == "Thickness")
            {
                double val = 1.0;
                if (!Client::Runtime::TryGetNumber(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Thickness expects a number");
                }
                obj->thickness = static_cast<float>(val);
                return 0;
            }
            if (prop == "Filled")
            {
                bool val = false;
                if (!Client::Runtime::TryGetBoolean(thread, valueIndex, val))
                {
                    return ThrowError(libBase, thread, "Filled expects a boolean");
                }
                obj->filled = val;
                return 0;
            }
            break;
        }
    }

    return ThrowError(libBase, thread, "Invalid or read-only Drawing property");
}

int DrawingObjectIndex(void* thread)
{
    const auto libBase = GetLibBase();
    auto* ud = TryGetDrawingUserdata(libBase, thread, 1);
    if (ud == nullptr)
    {
        return ThrowError(libBase, thread, "Expected a Drawing object");
    }

    std::string prop;
    if (!TryReadString(libBase, thread, 2, prop))
    {
        return ThrowError(libBase, thread, "Expected string property name");
    }

    return PushPropertyValue(libBase, thread, *ud, prop);
}

int DrawingObjectNewIndex(void* thread)
{
    const auto libBase = GetLibBase();
    auto* ud = TryGetDrawingUserdata(libBase, thread, 1);
    if (ud == nullptr)
    {
        return ThrowError(libBase, thread, "Expected a Drawing object");
    }

    std::string prop;
    if (!TryReadString(libBase, thread, 2, prop))
    {
        return ThrowError(libBase, thread, "Expected string property name");
    }

    if (Client::Runtime::GetTop(thread) < 3)
    {
        return ThrowError(libBase, thread, "Expected value for Drawing property");
    }

    return SetPropertyValue(libBase, thread, *ud, prop, 3);
}

int DrawingObjectToString(void* thread)
{
    const auto libBase = GetLibBase();
    auto* ud = TryGetDrawingUserdata(libBase, thread, 1);
    if (ud == nullptr)
    {
        const char* fallback = "Drawing";
        Client::Runtime::PushLString(libBase, thread, fallback, std::strlen(fallback));
        return 1;
    }

    std::string label = std::string("Drawing.") + Drawing::DrawingTypeName(ud->type);
    Client::Runtime::PushLString(libBase, thread, label.data(), label.size());
    return 1;
}

void PushOrCreateDrawingMetatable(std::uintptr_t libBase, void* thread)
{
    const int mtType = Client::Runtime::GetField(
        libBase,
        thread,
        Client::Runtime::kRegistryIndex,
        kDrawingMetatableKey);
    if (mtType == Client::Offsets::TValue::Table)
    {
        return;
    }
    Client::Runtime::Pop(thread, 1);

    Client::Runtime::CreateTable(libBase, thread, 0, 4);

    Execution::Environment::PushFunction(libBase, thread, "__index", &DrawingObjectIndex);
    Client::Runtime::SetField(libBase, thread, -2, "__index");

    Execution::Environment::PushFunction(libBase, thread, "__newindex", &DrawingObjectNewIndex);
    Client::Runtime::SetField(libBase, thread, -2, "__newindex");

    Execution::Environment::PushFunction(libBase, thread, "__tostring", &DrawingObjectToString);
    Client::Runtime::SetField(libBase, thread, -2, "__tostring");

    const char* locked = "The metatable is locked";
    Client::Runtime::PushLString(libBase, thread, locked, std::strlen(locked));
    Client::Runtime::SetField(libBase, thread, -2, "__metatable");

    Client::Runtime::PushValue(libBase, thread, -1);
    Client::Runtime::SetField(
        libBase,
        thread,
        Client::Runtime::kRegistryIndex,
        kDrawingMetatableKey);
}

int DrawingNew(void* thread)
{
    const auto libBase = GetLibBase();
    std::string typeName;
    if (!TryReadString(libBase, thread, 1, typeName))
    {
        return ThrowError(libBase, thread, "Drawing.new expects a string type name");
    }
    Diagnostics::Debug("drawing: Drawing.new(", typeName, ")");

    Drawing::DrawingType type{};
    if (!Drawing::TryParseDrawingType(typeName.c_str(), type))
    {
        return ThrowError(libBase, thread, "Invalid Drawing type");
    }

    auto obj = Drawing::DrawingStore::Instance().Create(type);
    void* raw = Client::Runtime::NewUserdataTagged(libBase, thread, sizeof(DrawingUserdata), 0);
    if (raw == nullptr)
    {
        Drawing::DrawingStore::Instance().Destroy(obj);
        return ThrowError(libBase, thread, "Failed to allocate Drawing userdata");
    }

    auto* ud = static_cast<DrawingUserdata*>(raw);
    ud->magic = kDrawingUserdataMagic;
    ud->type = type;
    ud->id = obj->id;

    PushOrCreateDrawingMetatable(libBase, thread);
    Client::Runtime::SetMetaTable(libBase, thread, -2);
    return 1;
}

int DrawingClear(void*)
{
    Drawing::DrawingStore::Instance().ClearAll();
    return 0;
}

int IsRenderObj(void* thread)
{
    const auto libBase = GetLibBase();
    const bool valid = TryGetDrawingUserdata(libBase, thread, 1) != nullptr;
    Client::Runtime::PushBoolean(thread, valid);
    return 1;
}

int GetRenderProperty(void* thread)
{
    const auto libBase = GetLibBase();
    auto* ud = TryGetDrawingUserdata(libBase, thread, 1);
    if (ud == nullptr)
    {
        return ThrowError(libBase, thread, "getrenderproperty expects a Drawing object");
    }

    std::string prop;
    if (!TryReadString(libBase, thread, 2, prop))
    {
        return ThrowError(libBase, thread, "getrenderproperty expects a string property name");
    }

    return PushPropertyValue(libBase, thread, *ud, prop);
}

int SetRenderProperty(void* thread)
{
    const auto libBase = GetLibBase();
    auto* ud = TryGetDrawingUserdata(libBase, thread, 1);
    if (ud == nullptr)
    {
        return ThrowError(libBase, thread, "setrenderproperty expects a Drawing object");
    }

    std::string prop;
    if (!TryReadString(libBase, thread, 2, prop))
    {
        return ThrowError(libBase, thread, "setrenderproperty expects a string property name");
    }

    if (Client::Runtime::GetTop(thread) < 3)
    {
        return ThrowError(libBase, thread, "setrenderproperty expects a value");
    }

    return SetPropertyValue(libBase, thread, *ud, prop, 3);
}

void InitializeDrawingNamespace(
    std::uintptr_t libBase,
    void* thread,
    int executorEnvIndex,
    bool executorEnvironmentCreated)
{
    Client::Runtime::CreateTable(libBase, thread, 0, 3);

    Execution::Environment::PushFunction(libBase, thread, "Drawing.new", &DrawingNew);
    Client::Runtime::SetField(libBase, thread, -2, "new");

    Execution::Environment::PushFunction(libBase, thread, "Drawing.clear", &DrawingClear);
    Client::Runtime::SetField(libBase, thread, -2, "clear");

    Client::Runtime::CreateTable(libBase, thread, 0, 4);
    Client::Runtime::PushNumber(thread, 0.0);
    Client::Runtime::SetField(libBase, thread, -2, "UI");
    Client::Runtime::PushNumber(thread, 1.0);
    Client::Runtime::SetField(libBase, thread, -2, "System");
    Client::Runtime::PushNumber(thread, 2.0);
    Client::Runtime::SetField(libBase, thread, -2, "Plex");
    Client::Runtime::PushNumber(thread, 3.0);
    Client::Runtime::SetField(libBase, thread, -2, "Monospace");
    Client::Runtime::SetField(libBase, thread, -2, "Fonts");

    Client::Runtime::PushValue(libBase, thread, -1);
    Client::Runtime::SetField(libBase, thread, Client::Runtime::kGlobalsIndex, "Drawing");

    if (executorEnvironmentCreated && executorEnvIndex > 0)
    {
        std::int32_t envType = 0;
        if (Client::Runtime::TryGetValueType(thread, executorEnvIndex, envType) &&
            envType == Client::Offsets::TValue::Table)
        {
            Client::Runtime::PushValue(libBase, thread, -1);
            Client::Runtime::SetField(libBase, thread, executorEnvIndex, "Drawing");
        }
    }

    Client::Runtime::Pop(thread, 1);
}

} // namespace

void RegisterDrawing(Execution::Environment& env)
{
    env.RegisterInitializer(&InitializeDrawingNamespace);
    env.RegisterFunction("isrenderobj", &IsRenderObj);
    env.RegisterFunction("getrenderproperty", &GetRenderProperty);
    env.RegisterFunction("setrenderproperty", &SetRenderProperty);
    env.RegisterFunction("cleardrawcache", &DrawingClear);
}

} // namespace Stride::Bridge::Library
