#nullable enable

using System;
using System.Collections.Generic;
using System.Linq;

namespace Ouranos.Foundry.Core.Attributes;

/// <summary>
/// Checks that every <see cref="RequiresPassesAttribute"/> dependency appears
/// earlier in an ordered pass list. A subclass satisfies a requirement for its base
/// pass, and inherits the requirements its base passes declare.
/// </summary>
public static class RequiresPassesValidator
{
    /// <summary>
    /// Returns one message per unsatisfied dependency; empty when the order is valid.
    /// </summary>
    public static IReadOnlyList<string> FindViolations(IEnumerable<Type> orderedPassTypes)
    {
        var violations = new List<string>();
        var visitedTypes = new List<Type>();

        foreach (var passType in orderedPassTypes)
        {
            foreach (var required in RequiredBy(passType))
            {
                if (!visitedTypes.Any(required.IsAssignableFrom))
                {
                    violations.Add(
                        $"{passType.Name} requires {required.Name} to run before it, "
                            + $"but {required.Name} was not found earlier in the pipeline."
                    );
                }
            }

            visitedTypes.Add(passType);
        }

        return violations;
    }

    // The attribute replaces rather than merges when inherited, so walk the base types:
    // a subclass keeps its base pass's requirements and can add its own.
    private static IEnumerable<Type> RequiredBy(Type passType)
    {
        var required = new List<Type>();
        for (var type = passType; type is not null; type = type.BaseType)
        {
            var attr =
                type.GetCustomAttributes(typeof(RequiresPassesAttribute), false).FirstOrDefault()
                as RequiresPassesAttribute;
            required.AddRange(attr?.RequiredPasses ?? []);
        }

        return required.Distinct();
    }
}
