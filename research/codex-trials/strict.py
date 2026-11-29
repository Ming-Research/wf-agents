"""A converter from the engine's form of return to the strict subset `codex exec --output-schema` takes, its inverse,
and a validator of the keywords the form uses (t2, t8).

Whom it serves: the trials t2 and t8. It goes with the other scripts of this directory.
"""


def to_strict(schema):
    if "anyOf" in schema:
        return {"anyOf": [to_strict(s) for s in schema["anyOf"]]}
    kind = schema.get("type")
    if kind == "object":
        props = schema.get("properties")
        extra = schema.get("additionalProperties")
        if props is None and isinstance(extra, dict):
            return {"type": "array", "items": {
                "type": "object", "properties": {"key": {"type": "string"}, "value": to_strict(extra)},
                "required": ["key", "value"], "additionalProperties": False}}
        props = props or {}
        required = set(schema.get("required") or [])
        out = {}
        for key, sub in props.items():
            strict = to_strict(sub)
            out[key] = strict if key in required else {"anyOf": [strict, {"type": "null"}]}
        return {"type": "object", "properties": out, "required": list(out), "additionalProperties": False}
    if kind == "array":
        return {"type": "array", "items": to_strict(schema["items"])}
    return {k: v for k, v in schema.items() if k in ("type", "enum")}


def depth(schema):
    """Levels of objects the schema nests (the service allows 10)."""
    if "anyOf" in schema:
        return max(depth(s) for s in schema["anyOf"])
    kind = schema.get("type")
    if kind == "object":
        return 1 + max([depth(s) for s in (schema.get("properties") or {}).values()] or [0])
    if kind == "array":
        return depth(schema["items"])
    return 0


def from_strict(value, schema):
    """Undo to_strict on a value the model gave: nulls of optional keys dropped, key-value arrays made maps."""
    if "anyOf" in schema:
        for branch in schema["anyOf"]:
            candidate = from_strict(value, branch)
            if not validate(candidate, branch):
                return candidate
        return value
    kind = schema.get("type")
    if kind == "object" and isinstance(value, (dict, list)):
        props = schema.get("properties")
        extra = schema.get("additionalProperties")
        if props is None and isinstance(extra, dict) and isinstance(value, list):
            return {item["key"]: from_strict(item["value"], extra) for item in value}
        if props is not None and isinstance(value, dict):
            required = set(schema.get("required") or [])
            out = {}
            for key, sub in props.items():
                if key in value and (value[key] is not None or key in required):
                    out[key] = from_strict(value[key], sub)
            return out
    if kind == "array" and isinstance(value, list):
        return [from_strict(v, schema["items"]) for v in value]
    return value


def validate(value, schema, path="$"):
    """The errors of `value` against `schema`, for the keywords the engine's form uses."""
    errors = []
    if "anyOf" in schema:
        if not any(not validate(value, s, path) for s in schema["anyOf"]):
            errors.append("%s matches no branch of anyOf" % path)
        return errors
    kind = schema.get("type")
    kinds = {"object": dict, "array": list, "string": str, "boolean": bool, "integer": int, "number": (int, float)}
    if kind in kinds:
        ok = isinstance(value, kinds[kind]) and not (kind in ("integer", "number") and isinstance(value, bool))
        if not ok:
            return ["%s is not %s" % (path, kind)]
    if "enum" in schema and value not in schema["enum"]:
        errors.append("%s is not one of %s" % (path, schema["enum"]))
    if kind == "object":
        props = schema.get("properties") or {}
        for key in schema.get("required") or []:
            if key not in value:
                errors.append("%s lacks %s" % (path, key))
        extra = schema.get("additionalProperties")
        for key, sub in value.items():
            if key in props:
                errors += validate(sub, props[key], "%s.%s" % (path, key))
            elif isinstance(extra, dict):
                errors += validate(sub, extra, "%s.%s" % (path, key))
            elif extra is False:
                errors.append("%s has %s that the form does not" % (path, key))
        if "minProperties" in schema and len(value) < schema["minProperties"]:
            errors.append("%s has fewer than %d properties" % (path, schema["minProperties"]))
        if "maxProperties" in schema and len(value) > schema["maxProperties"]:
            errors.append("%s has more than %d properties" % (path, schema["maxProperties"]))
    if kind == "array":
        for i, item in enumerate(value):
            errors += validate(item, schema["items"], "%s[%d]" % (path, i))
    return errors
