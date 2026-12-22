test("infinite recursion", () => {
    function infiniteRecursion() {
        infiniteRecursion();
    }

    try {
        infiniteRecursion();
    } catch (e) {
        expect(e).toBeInstanceOf(RangeError);
        expect(e.name).toBe("RangeError");
        expect(e.message).toBe("Maximum call stack size exceeded");
    }

    expect(() => {
        JSON.stringify({}, () => ({ foo: "bar" }));
    }).toThrowWithMessage(RangeError, "Maximum call stack size exceeded");

    expect(() => {
        new Proxy({}, { get: (_, __, p) => p.foo }).foo;
    }).toThrowWithMessage(RangeError, "Maximum call stack size exceeded");

    expect(() => {
        function outer() {
            async function inner() {
                await outer;
            }
            inner();
            outer();
        }

        outer();
    }).toThrowWithMessage(RangeError, "Maximum call stack size exceeded");
});

test("async-from-sync iterators created at the call stack size limit", () => {
    // Every frame of the recursion starts a for-await loop over an array, the deepest ones with almost no stack left,
    // and its async function catches the overflow in its rejected promise. See #12217.
    const recurse = async () => {
        try {
            recurse();
        } catch {}
        for await (const _ of [0]);
    };
    expect(() => {
        recurse();
        gc();
    }).not.toThrow();
});
