#!/usr/bin/env bash
# Temporary: see .github/workflows/probe-swift-format.yml.
set -u
swift --version
swift format --version || true
swift format lint --strict --recursive checks/Sources checks/Tests checks/Package.swift
echo "lint-current=$?"

cat >checks/Sources/HakoDriver/Messy.swift <<'SW'
import Foundation
struct  Messy{
let a:Int ; var b = [1,2,
3]
   func f( x : Int )->Int{ if x>1 {return x} else { return 0 } }
let veryLongName = someFunctionCall(argumentNumberOne: 1, argumentNumberTwo: 2, argumentNumberThree: 3, four: 4)
}
SW
swift format lint --strict --recursive checks/Sources checks/Tests checks/Package.swift >lint.txt 2>&1
echo "lint-messy=$?"
sed "s#$PWD/##" lint.txt | sort
swift format format checks/Sources/HakoDriver/Messy.swift | tee formatted.txt
echo "messy-sha=$(shasum -a 256 <formatted.txt)"
rm checks/Sources/HakoDriver/Messy.swift
echo "all-sha=$(find checks -name '*.swift' | sort | xargs -n1 swift format format | shasum -a 256)"
