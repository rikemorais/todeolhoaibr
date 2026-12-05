.PHONY: clean clean-cov clean-all size limpa limpa-dry limpa-tudo

# Remove artefatos de compilação (debug + release), mantém coverage
clean:
	cargo clean

# Remove apenas artefatos de coverage (llvm-cov)
clean-cov:
	cargo clean --target-dir target/llvm-cov-target

# Remove tudo: compilação, coverage e logs de QA
clean-all: clean clean-cov
	rm -f target/qa-*.log

# Poda o target/ só se passar do limite (30 GB por padrão): logs de QA,
# llvm-cov, incremental e exemplos; se ainda estourar, descarta o debug.
limpa:
	./scripts/limpa-target.sh

limpa-dry:
	./scripts/limpa-target.sh --dry-run

# Reset completo do target/ (o próximo build recompila tudo)
limpa-tudo:
	./scripts/limpa-target.sh --tudo

# Mostra quanto cada subpasta do target ocupa
size:
	@du -sh target/*/ 2>/dev/null | sort -rh || echo "target/ não existe"
	@echo "---"
	@du -sh target/ 2>/dev/null || echo "target/ não existe"
