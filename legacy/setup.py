from setuptools import setup

setup(
    name="zepa-lang",
    version="0.2.0",
    description="Zepa: a beginner-friendly Web and AI programming language",
    py_modules=["zap"],
    python_requires=">=3.9",
    entry_points={"console_scripts": ["zepa=zap:main"]},
)
